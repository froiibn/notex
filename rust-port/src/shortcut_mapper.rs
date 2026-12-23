use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{self, Read},
    os::windows::fs::OpenOptionsExt,
    path::PathBuf,
    ptr::null,
    rc::Rc,
};

use crate::plugins::{PluginShortcut, ShortcutKey};
use crate::shortcuts_xml::{self, Element};
use quick_xml::events::{BytesEnd, BytesStart, Event};
use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    Foundation::HWND,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use windows_sys::core::w;

pub const SHORTCUT_MAPPER: u16 = 48009;
const MODIFIERS: u8 = FCONTROL | FALT | FSHIFT;
const PROFILE_LIMIT: u64 = 128 * 1024;
const FILTER: i32 = 1200;
const FILTER_CLEAR: i32 = 1201;
const COMMANDS: i32 = 1202;
const CTRL: i32 = 1203;
const ALT: i32 = 1204;
const SHIFT: i32 = 1205;
const KEY: i32 = 1206;
const ASSIGN: i32 = 1207;
const CLEAR: i32 = 1208;
const RESET: i32 = 1209;
const STATUS: i32 = 1210;

#[derive(Clone)]
pub struct Command {
    pub id: u16,
    pub label: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub(crate) struct Binding {
    key: u16,
    modifiers: u8,
}

type Overrides = BTreeMap<u16, Option<Binding>>;

#[derive(Clone, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
struct PluginIdentity {
    module: Vec<u16>,
    internal_id: u16,
}

impl PluginIdentity {
    fn new(mut module: Vec<u16>, internal_id: u16) -> Self {
        for unit in &mut module {
            if (u16::from(b'A')..=u16::from(b'Z')).contains(unit) {
                *unit += u16::from(b'a' - b'A');
            }
        }
        Self {
            module,
            internal_id,
        }
    }
}

#[derive(Clone, Default, Eq, PartialEq)]
struct Profile {
    commands: Overrides,
    plugins: BTreeMap<PluginIdentity, Option<Binding>>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ProfileFile {
    commands: Overrides,
    plugins: Vec<(PluginIdentity, Option<Binding>)>,
}

fn legacy_plugin_shortcuts() -> io::Result<BTreeMap<PluginIdentity, Option<Binding>>> {
    let Some(profile) = crate::identity::profile_dir() else {
        return Ok(BTreeMap::new());
    };
    shortcuts_xml::read(&profile, |root| {
        let mut keys = BTreeMap::new();
        for entry in root
            .children("PluginCommands")
            .flat_map(|section| section.children("PluginCommand"))
        {
            if let Some(module) = entry.attribute("moduleName")?
                && let Some(internal_id) = entry.number("internalID")?
                && let Some(binding) = Binding::from_xml(entry)?
            {
                keys.insert(
                    PluginIdentity::new(module.encode_utf16().collect(), internal_id),
                    binding,
                );
            }
        }
        Ok(keys)
    })
}

#[derive(Default)]
pub struct LegacyShortcuts(BTreeMap<(u16, usize), Option<Binding>>);

impl LegacyShortcuts {
    pub fn load(resolve: impl Fn(u16) -> Option<u16>) -> io::Result<Self> {
        let Some(profile) = crate::identity::profile_dir() else {
            return Ok(Self::default());
        };
        shortcuts_xml::read(&profile, |root| {
            let mut legacy = Self::default();
            for entry in root
                .children("InternalCommands")
                .flat_map(|section| section.children("Shortcut"))
            {
                if let Some(command) = entry.number("id")?.and_then(&resolve)
                    && let Some(binding) = Binding::from_xml(entry)?
                {
                    let nth = usize::from(entry.number::<u8>("nth")? == Some(1));
                    legacy.0.insert((command, nth), binding);
                }
            }
            Ok(legacy)
        })
    }

    pub fn contains(&self, command: u16) -> bool {
        self.0.contains_key(&(command, 0)) || self.0.contains_key(&(command, 1))
    }

    pub fn apply(self, defaults: Vec<ACCEL>, protected: impl Iterator<Item = ACCEL>) -> Vec<ACCEL> {
        if self.0.is_empty() {
            return defaults;
        }
        let mut slots = HashMap::new();
        let unchanged = defaults.into_iter().filter(|accel| {
            let nth = slots.entry(accel.cmd).or_insert(0);
            let unchanged = !self.0.contains_key(&(accel.cmd, *nth));
            *nth += 1;
            unchanged
        });
        let imported = self.0.iter().filter_map(|(&(command, _), binding)| {
            binding.map(|binding| binding.accelerator(command))
        });
        let mut assigned: HashMap<_, _> = protected
            .map(|accel| (accelerator_key(&accel), accel.cmd))
            .collect();
        imported
            .chain(unchanged)
            .filter(|accel| {
                *assigned.entry(accelerator_key(accel)).or_insert(accel.cmd) == accel.cmd
            })
            .collect()
    }
}

fn accelerator_key(accel: &ACCEL) -> (Binding, u8) {
    (Binding::from_accel(accel), accel.fVirt & FVIRTKEY)
}

impl Binding {
    pub(crate) fn combinations() -> impl Iterator<Item = Self> {
        keys().iter().flat_map(|&(key, _)| {
            (0..8).map(move |modifiers| Self {
                key,
                modifiers: modifiers << 2,
            })
        })
    }

    pub(crate) fn from_label(label: &str) -> io::Result<Option<Self>> {
        let mut remaining = label.trim();
        if remaining.is_empty() {
            return Ok(None);
        }
        let mut modifiers = 0;
        while let Some((name, rest)) = remaining.split_once('+') {
            let flag = if name.trim().eq_ignore_ascii_case("Ctrl") {
                FCONTROL
            } else if name.trim().eq_ignore_ascii_case("Alt") {
                FALT
            } else if name.trim().eq_ignore_ascii_case("Shift") {
                FSHIFT
            } else {
                break;
            };
            if modifiers & flag != 0 {
                return Err(io::Error::other("Specify each shortcut modifier once."));
            }
            modifiers |= flag;
            remaining = rest.trim();
        }
        let key = keys()
            .iter()
            .find_map(|(key, name)| name.eq_ignore_ascii_case(remaining).then_some(*key))
            .ok_or_else(|| io::Error::other("Enter a supported key such as Ctrl+Shift+F8."))?;
        let binding = Self { key, modifiers };
        binding.validate()?;
        Ok(Some(binding))
    }

    pub(crate) fn put_xml(node: &mut BytesStart<'_>, binding: Option<Self>) {
        let modifiers = binding.map_or(0, |binding| binding.modifiers);
        for (name, flag) in [("Ctrl", FCONTROL), ("Alt", FALT), ("Shift", FSHIFT)] {
            node.push_attribute((name, if modifiers & flag == 0 { "no" } else { "yes" }));
        }
        node.push_attribute((
            "Key",
            binding
                .map_or(0, |binding| binding.key)
                .to_string()
                .as_str(),
        ));
    }

    pub(crate) fn from_xml(entry: &Element<'_>) -> io::Result<Option<Option<Self>>> {
        let Some(key) = entry.number::<u8>("Key")? else {
            return Ok(None);
        };
        if key == 0 {
            return Ok(Some(None));
        }
        let mut modifiers = 0;
        for (name, flag) in [("Ctrl", FCONTROL), ("Alt", FALT), ("Shift", FSHIFT)] {
            if entry.attribute(name)?.as_deref() == Some("yes") {
                modifiers |= flag;
            }
        }
        let binding = Self {
            key: key.into(),
            modifiers,
        };
        Ok(binding.validate().ok().map(|_| Some(binding)))
    }

    pub(crate) fn from_accel(accel: &ACCEL) -> Self {
        Self {
            key: accel.key,
            modifiers: accel.fVirt & MODIFIERS,
        }
    }

    pub(crate) fn accelerator(self, command: u16) -> ACCEL {
        ACCEL {
            key: self.key,
            fVirt: self.modifiers | FVIRTKEY,
            cmd: command,
        }
    }

    pub(crate) fn validate(self) -> io::Result<()> {
        if self.modifiers & !MODIFIERS != 0 || !keys().iter().any(|&(key, _)| key == self.key) {
            return Err(io::Error::other("Choose a supported shortcut key."));
        }
        let typed = matches!(
            self.key,
            VK_0..=VK_9 | VK_A..=VK_Z | VK_SPACE | VK_CAPITAL | VK_BACK | VK_RETURN
        );
        if typed && self.modifiers & (FCONTROL | FALT) == 0 {
            return Err(io::Error::other("This key requires Ctrl or Alt."));
        }
        Ok(())
    }

    pub(crate) fn label(self) -> String {
        let mut label = String::new();
        for (flag, name) in [(FCONTROL, "Ctrl+"), (FALT, "Alt+"), (FSHIFT, "Shift+")] {
            if self.modifiers & flag != 0 {
                label.push_str(name);
            }
        }
        if let Some((_, name)) = keys().iter().find(|&&(key, _)| key == self.key) {
            label.push_str(name);
        } else {
            label.push_str(&format!("0x{:02X}", self.key));
        }
        label
    }
}

pub struct NativeTable(HACCEL);

impl NativeTable {
    pub(crate) fn create(accelerators: &[ACCEL]) -> io::Result<Self> {
        if accelerators.is_empty() {
            return Ok(Self(std::ptr::null_mut()));
        }
        let handle =
            unsafe { CreateAcceleratorTableW(accelerators.as_ptr(), accelerators.len() as i32) };
        if handle.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(handle))
        }
    }

    pub(crate) fn bindings(&self) -> Vec<Binding> {
        if self.0.is_null() {
            return Vec::new();
        }
        let count = unsafe { CopyAcceleratorTableW(self.0, std::ptr::null_mut(), 0) };
        if count <= 0 {
            return Vec::new();
        }
        let mut items = vec![
            ACCEL {
                fVirt: 0,
                key: 0,
                cmd: 0
            };
            count as usize
        ];
        let copied = unsafe { CopyAcceleratorTableW(self.0, items.as_mut_ptr(), count) };
        items.truncate(copied.max(0) as usize);
        items.iter().map(Binding::from_accel).collect()
    }

    pub fn handle(&self) -> HACCEL {
        self.0
    }
}

impl Drop for NativeTable {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { DestroyAcceleratorTable(self.0) };
        }
    }
}

pub struct Mapper {
    defaults: Vec<ACCEL>,
    fixed: Vec<ACCEL>,
    reserved_native: Vec<ACCEL>,
    commands: Vec<Command>,
    profile: Profile,
    overrides: Overrides,
    plugin_ids: BTreeMap<u16, PluginIdentity>,
    disabled: HashSet<u16>,
    plugin_changes: Vec<(u16, ShortcutKey)>,
    table: Rc<NativeTable>,
}

pub(crate) fn write_legacy(
    writer: &mut shortcuts_xml::LegacyWriter<'_>,
    source: Option<&Element<'_>>,
    mapper: Option<&Mapper>,
    legacy_id: impl Fn(u16) -> Option<u16>,
) -> io::Result<()> {
    let mut commands = BTreeMap::new();
    for entry in source
        .into_iter()
        .flat_map(|source| source.children("InternalCommands"))
        .flat_map(|section| section.children("Shortcut"))
    {
        if let (Some(id), Some(binding)) = (entry.number::<u16>("id")?, Binding::from_xml(entry)?) {
            let second = entry.number::<u8>("nth")? == Some(1);
            commands.insert((id, second), binding);
        }
    }

    let mut plugins = BTreeMap::new();
    for entry in source
        .into_iter()
        .flat_map(|source| source.children("PluginCommands"))
        .flat_map(|section| section.children("PluginCommand"))
    {
        if let (Some(module), Some(internal_id), Some(binding)) = (
            entry.attribute("moduleName")?,
            entry.number("internalID")?,
            Binding::from_xml(entry)?,
        ) {
            plugins.insert(
                PluginIdentity::new(module.encode_utf16().collect(), internal_id),
                binding,
            );
        }
    }

    if let Some(mapper) = mapper {
        for (&native, &binding) in &mapper.profile.commands {
            if let Some(id) = legacy_id(native) {
                commands.insert((id, false), binding);
                // The native override replaces all defaults. The original
                // ignores this row for commands with no second binding.
                commands.insert((id, true), None);
            }
        }
        plugins.extend(
            mapper
                .profile
                .plugins
                .iter()
                .map(|(id, binding)| (id.clone(), *binding)),
        );
    }

    writer.write_event(Event::Start(BytesStart::new("InternalCommands")))?;
    for ((id, second), binding) in commands {
        let mut node = BytesStart::new("Shortcut");
        node.push_attribute(("id", id.to_string().as_str()));
        if second {
            node.push_attribute(("nth", "1"));
        }
        Binding::put_xml(&mut node, binding);
        writer.write_event(Event::Empty(node))?;
    }
    writer.write_event(Event::End(BytesEnd::new("InternalCommands")))?;

    writer.write_event(Event::Start(BytesStart::new("PluginCommands")))?;
    for (id, binding) in plugins {
        let mut node = BytesStart::new("PluginCommand");
        let module = String::from_utf16(&id.module)
            .map_err(|_| io::Error::other("A plugin name cannot be represented in XML"))?;
        shortcuts_xml::put_attribute(&mut node, "moduleName", &module)?;
        node.push_attribute(("internalID", id.internal_id.to_string().as_str()));
        Binding::put_xml(&mut node, binding);
        writer.write_event(Event::Empty(node))?;
    }
    writer.write_event(Event::End(BytesEnd::new("PluginCommands")))
}

impl Mapper {
    pub fn new(
        defaults: Vec<ACCEL>,
        fixed: Vec<ACCEL>,
        mut commands: Vec<Command>,
    ) -> io::Result<Self> {
        for accelerator in &defaults {
            if commands.iter().all(|command| command.id != accelerator.cmd) {
                commands.push(Command {
                    id: accelerator.cmd,
                    label: format!("Command {}", accelerator.cmd),
                });
            }
        }
        commands.sort_by_cached_key(|command| command.label.to_lowercase());
        let mut unique = HashSet::new();
        commands.retain(|command| unique.insert(command.id));
        let accelerators: Vec<_> = defaults.iter().chain(&fixed).copied().collect();
        Ok(Self {
            defaults,
            fixed,
            reserved_native: Vec::new(),
            commands,
            profile: Profile::default(),
            overrides: Overrides::new(),
            plugin_ids: BTreeMap::new(),
            disabled: HashSet::new(),
            plugin_changes: Vec::new(),
            table: Rc::new(NativeTable::create(&accelerators)?),
        })
    }

    pub fn configure_plugins(&mut self, plugins: Vec<PluginShortcut>) -> io::Result<()> {
        if plugins.is_empty() {
            return Ok(());
        }
        let legacy = legacy_plugin_shortcuts();
        let mut plugin_ids = BTreeMap::new();
        let mut imported = BTreeMap::new();
        let mut commands = self.commands.clone();
        for plugin in plugins {
            let id = plugin.id;
            let identity = PluginIdentity::new(plugin.module, plugin.internal_id);
            if let Some(binding) = legacy.as_ref().ok().and_then(|keys| keys.get(&identity)) {
                imported.insert(id, *binding);
            }
            plugin_ids.insert(id, identity);
            commands.push(Command {
                id,
                label: plugin.label,
            });
        }
        // Remove all imported commands' defaults first. A legacy profile can
        // exchange two plugin shortcuts without creating a final conflict.
        let mut fixed: Vec<_> = self
            .fixed
            .iter()
            .copied()
            .filter(|accel| !imported.contains_key(&accel.cmd))
            .collect();
        let is_free = |binding: &ACCEL, fixed: &[ACCEL]| {
            !self
                .defaults
                .iter()
                .chain(fixed)
                .chain(&self.reserved_native)
                .any(|other| accelerator_key(other) == accelerator_key(binding))
        };
        let mut rejected = HashSet::new();
        for (id, binding) in imported {
            if let Some(binding) = binding.map(|binding| binding.accelerator(id)) {
                if is_free(&binding, &fixed) {
                    fixed.push(binding);
                } else {
                    rejected.insert(id);
                }
            }
        }
        for fallback in &self.fixed {
            if rejected.contains(&fallback.cmd) && is_free(fallback, &fixed) {
                fixed.push(*fallback);
            }
        }
        commands.sort_by_cached_key(|command| command.label.to_lowercase());
        let accelerators: Vec<_> = self.defaults.iter().chain(&fixed).copied().collect();
        let table = NativeTable::create(&accelerators)?;
        self.fixed = fixed;
        self.commands = commands;
        self.plugin_ids = plugin_ids;
        self.table = Rc::new(table);
        legacy.map(|_| ())
    }

    pub fn reload(&mut self) -> io::Result<()> {
        let profile = load()?;
        let mut overrides = profile.commands.clone();
        for (&id, identity) in &self.plugin_ids {
            overrides.remove(&id);
            if let Some(&binding) = profile.plugins.get(identity) {
                overrides.insert(id, binding);
            }
        }
        self.keep_chosen(&mut overrides);
        let table = NativeTable::create(&self.effective(&overrides)?)?;
        self.profile = profile;
        self.overrides = overrides;
        self.table = Rc::new(table);
        Ok(())
    }

    /// A shortcut the user chose earlier wins over the default of a newer command.
    fn keep_chosen(&self, overrides: &mut Overrides) {
        let chosen: HashSet<_> = self
            .commands
            .iter()
            .filter_map(|command| *overrides.get(&command.id)?)
            .collect();
        for accel in &self.defaults {
            if chosen.contains(&Binding::from_accel(accel)) {
                overrides.entry(accel.cmd).or_insert(None);
            }
        }
    }

    pub fn edit(&mut self, owner: HWND) -> io::Result<bool> {
        let Some((overrides, touched)) = show(owner, self)? else {
            return Ok(false);
        };
        self.commit(overrides, touched)
    }

    fn commit(&mut self, overrides: Overrides, touched: HashSet<u16>) -> io::Result<bool> {
        let mut disabled = self.disabled.clone();
        disabled.retain(|id| !touched.contains(id));
        if overrides == self.overrides && disabled == self.disabled {
            return Ok(false);
        }
        let table = NativeTable::create(&self.effective_with_disabled(&overrides, &disabled)?)?;
        let mut profile = self.profile.clone();
        profile.commands = overrides.clone();
        for (&id, identity) in &self.plugin_ids {
            match profile.commands.remove(&id) {
                Some(binding) => {
                    profile.plugins.insert(identity.clone(), binding);
                }
                None => {
                    profile.plugins.remove(identity);
                }
            }
        }
        if profile != self.profile {
            save(&profile, &self.profile)?;
        }
        let mut changes = Vec::new();
        for &id in self.plugin_ids.keys() {
            let previous = self.plugin_shortcut(id);
            let current = self.shortcut_with_disabled(id, &overrides, &disabled);
            if previous != current {
                changes.push((id, current.unwrap_or_default()));
            }
        }
        self.profile = profile;
        self.overrides = overrides;
        self.disabled = disabled;
        self.plugin_changes.extend(changes);
        self.table = Rc::new(table);
        Ok(true)
    }

    pub fn table(&self) -> Rc<NativeTable> {
        Rc::clone(&self.table)
    }

    pub fn plugin_shortcut(&self, id: u16) -> Option<ShortcutKey> {
        self.plugin_ids
            .contains_key(&id)
            .then(|| self.shortcut_with_disabled(id, &self.overrides, &self.disabled))
            .flatten()
    }

    fn shortcut_with_disabled(
        &self,
        id: u16,
        overrides: &Overrides,
        disabled: &HashSet<u16>,
    ) -> Option<ShortcutKey> {
        if disabled.contains(&id) {
            return None;
        }
        self.first_binding(id, overrides)
            .and_then(|binding| ShortcutKey::from_accelerator(binding.accelerator(id)))
    }

    pub fn remove_fixed(&mut self, id: u16) -> io::Result<bool> {
        if !(self.plugin_ids.contains_key(&id) || self.fixed.iter().any(|accel| accel.cmd == id))
            || self
                .shortcut_with_disabled(id, &self.overrides, &self.disabled)
                .is_none()
        {
            return Ok(false);
        }
        let mut disabled = self.disabled.clone();
        disabled.insert(id);
        let table =
            NativeTable::create(&self.effective_with_disabled(&self.overrides, &disabled)?)?;
        self.disabled = disabled;
        self.table = Rc::new(table);
        Ok(true)
    }

    pub fn take_plugin_changes(&mut self) -> Vec<(u16, ShortcutKey)> {
        std::mem::take(&mut self.plugin_changes)
    }

    pub fn reserve_native(&mut self, native: Vec<ACCEL>) {
        self.reserved_native = native;
    }

    pub fn managed_ids(&self) -> impl Iterator<Item = u16> + '_ {
        self.commands.iter().map(|command| command.id)
    }

    pub fn binding_label(&self, id: u16) -> Option<String> {
        if self.disabled.contains(&id) {
            None
        } else {
            self.label(id, &self.overrides)
        }
    }

    pub fn update_menu(&self, menu: HMENU) -> io::Result<()> {
        let managed: HashSet<_> = self.managed_ids().collect();
        walk_menu(menu, &mut |menu, index, id, text| {
            if !managed.contains(&id) {
                return Ok(());
            }
            let mut label = menu_caption(text).to_owned();
            if let Some(binding) = self.binding_label(id) {
                label.push('\t');
                label.push_str(&binding);
            }
            if label != text {
                let mut label = wide(&label);
                let info = MENUITEMINFOW {
                    cbSize: size_of::<MENUITEMINFOW>() as u32,
                    fMask: MIIM_STRING,
                    dwTypeData: label.as_mut_ptr(),
                    ..Default::default()
                };
                if unsafe { SetMenuItemInfoW(menu, index, 1, &info) } == 0 {
                    return Err(io::Error::last_os_error());
                }
            }
            Ok(())
        })
    }

    fn label(&self, id: u16, overrides: &Overrides) -> Option<String> {
        if let Some(binding) = overrides.get(&id) {
            return binding.map(Binding::label);
        }
        let labels: Vec<_> = self
            .defaults
            .iter()
            .chain(&self.fixed)
            .filter(|accel| accel.cmd == id)
            .map(|accel| Binding::from_accel(accel).label())
            .collect();
        (!labels.is_empty()).then(|| labels.join(" or "))
    }

    fn first_binding(&self, id: u16, overrides: &Overrides) -> Option<Binding> {
        overrides.get(&id).copied().unwrap_or_else(|| {
            self.defaults
                .iter()
                .chain(&self.fixed)
                .find(|accel| accel.cmd == id)
                .map(Binding::from_accel)
        })
    }

    fn effective(&self, overrides: &Overrides) -> io::Result<Vec<ACCEL>> {
        self.effective_with_disabled(overrides, &self.disabled)
    }

    fn effective_with_disabled(
        &self,
        overrides: &Overrides,
        disabled: &HashSet<u16>,
    ) -> io::Result<Vec<ACCEL>> {
        for command in &self.commands {
            if let Some(Some(binding)) = overrides.get(&command.id) {
                self.validate_binding(command.id, *binding)?;
            }
        }
        let mut accelerators: Vec<_> = self.candidates(overrides).collect();
        let mut seen = HashMap::new();
        for accel in &accelerators {
            let binding = Binding::from_accel(accel);
            if let Some(previous) = seen.insert((binding, accel.fVirt & FVIRTKEY), accel.cmd)
                && previous != accel.cmd
            {
                return Err(self.conflict(binding, previous));
            }
        }
        accelerators.retain(|accelerator| !disabled.contains(&accelerator.cmd));
        Ok(accelerators)
    }

    fn candidates<'a>(&'a self, overrides: &'a Overrides) -> impl Iterator<Item = ACCEL> + 'a {
        let unchanged = self
            .defaults
            .iter()
            .chain(&self.fixed)
            .copied()
            .filter(|accel| !overrides.contains_key(&accel.cmd));
        let changed = self.commands.iter().filter_map(|command| {
            overrides
                .get(&command.id)
                .and_then(|binding| binding.map(|binding| binding.accelerator(command.id)))
        });
        unchanged.chain(changed)
    }

    fn validate_change(&self, id: u16, draft: &Overrides) -> io::Result<()> {
        if let Some(Some(binding)) = draft.get(&id) {
            self.validate_binding(id, *binding)?;
        }
        for changed in self.candidates(draft).filter(|accel| accel.cmd == id) {
            let binding = Binding::from_accel(&changed);
            if let Some(other) = self.candidates(draft).find(|other| {
                other.cmd != id
                    && other.fVirt & FVIRTKEY == changed.fVirt & FVIRTKEY
                    && Binding::from_accel(other) == binding
            }) {
                return Err(self.conflict(binding, other.cmd));
            }
        }
        Ok(())
    }

    fn validate_binding(&self, id: u16, binding: Binding) -> io::Result<()> {
        binding.validate()?;
        if self.reserved_native.iter().any(|native| {
            native.cmd != id
                && native.fVirt & FVIRTKEY != 0
                && Binding::from_accel(native) == binding
        }) {
            return Err(io::Error::other(format!(
                "{} is already assigned to a native editor shortcut.",
                binding.label(),
            )));
        }
        Ok(())
    }

    fn conflict(&self, binding: Binding, command: u16) -> io::Error {
        io::Error::other(format!(
            "{} is already assigned to {}.",
            binding.label(),
            self.command_name(command),
        ))
    }

    fn command_name(&self, id: u16) -> &str {
        self.commands
            .iter()
            .find(|command| command.id == id)
            .map_or("a loaded plugin shortcut", |command| &command.label)
    }
}

pub fn commands_from_menu(menu: HMENU, include: impl Fn(u16) -> bool) -> Vec<Command> {
    let mut commands = Vec::new();
    let _ = walk_menu(menu, &mut |_, _, id, text| {
        if include(id) {
            let mut chars = menu_caption(text).chars().peekable();
            let mut label = String::new();
            while let Some(character) = chars.next() {
                if character == '&' {
                    if chars.next_if_eq(&'&').is_some() {
                        label.push('&');
                    }
                } else {
                    label.push(character);
                }
            }
            commands.push(Command { id, label });
        }
        Ok(())
    });
    commands
}

fn menu_caption(text: &str) -> &str {
    text.split_once('\t').map_or(text, |(caption, _)| caption)
}

fn walk_menu(
    menu: HMENU,
    visit: &mut impl FnMut(HMENU, u32, u16, &str) -> io::Result<()>,
) -> io::Result<()> {
    let count = unsafe { GetMenuItemCount(menu) };
    if count < 0 {
        return Err(io::Error::last_os_error());
    }
    for position in 0..count as u32 {
        let mut info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_ID | MIIM_FTYPE | MIIM_SUBMENU | MIIM_STRING,
            ..Default::default()
        };
        if unsafe { GetMenuItemInfoW(menu, position, 1, &mut info) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if !info.hSubMenu.is_null() {
            walk_menu(info.hSubMenu, visit)?;
        } else if info.fType & (MFT_SEPARATOR | MFT_OWNERDRAW | MFT_BITMAP) == 0
            && let Ok(id) = u16::try_from(info.wID)
            && id != 0
            && info.cch > 0
        {
            let mut text = vec![0; info.cch as usize + 1];
            info.dwTypeData = text.as_mut_ptr();
            info.cch = text.len() as u32;
            if unsafe { GetMenuItemInfoW(menu, position, 1, &mut info) } == 0 {
                return Err(io::Error::last_os_error());
            }
            visit(
                menu,
                position,
                id,
                &String::from_utf16_lossy(&text[..info.cch as usize]),
            )?;
        }
    }
    Ok(())
}

fn profile_path() -> Option<PathBuf> {
    crate::identity::profile_dir().map(|dir| dir.join("shortcut-mapper.json"))
}

fn load() -> io::Result<Profile> {
    let Some(path) = profile_path() else {
        return Ok(Profile::default());
    };
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Profile::default()),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(PROFILE_LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > PROFILE_LIMIT {
        return Err(io::Error::other(
            "Shortcut settings exceed the profile limit.",
        ));
    }
    Ok(match serde_json::from_slice::<ProfileFile>(&bytes) {
        Ok(file) => Profile {
            commands: file.commands,
            plugins: file
                .plugins
                .into_iter()
                .map(|(identity, binding)| {
                    (
                        PluginIdentity::new(identity.module, identity.internal_id),
                        binding,
                    )
                })
                .collect(),
        },
        // Parse the old numeric-keyed map directly. Serde's buffered
        // untagged-enum deserializer loses JSON's numeric map-key handling.
        Err(_) => Profile {
            commands: serde_json::from_slice(&bytes)?,
            plugins: BTreeMap::new(),
        },
    })
}

fn save(profile: &Profile, previous: &Profile) -> io::Result<()> {
    let Some(path) = profile_path() else {
        return Ok(());
    };
    let directory = path
        .parent()
        .expect("shortcut settings include the profile");
    fs::create_dir_all(directory)?;
    let _lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(directory.join("shortcut-mapper.lock"))?;
    if load()? != *previous {
        return Err(io::Error::other(
            "Shortcut settings changed in another window. Restart this window to edit them.",
        ));
    }
    let text = if profile.plugins.is_empty() {
        serde_json::to_string_pretty(&profile.commands)?
    } else {
        serde_json::to_string_pretty(&ProfileFile {
            commands: profile.commands.clone(),
            plugins: profile
                .plugins
                .iter()
                .map(|(key, &binding)| (key.clone(), binding))
                .collect(),
        })?
    };
    if text.len() as u64 > PROFILE_LIMIT {
        return Err(io::Error::other(
            "Shortcut settings exceed the profile limit.",
        ));
    }
    crate::document::save(&path, &text, crate::document::Encoding::Utf8)
}

fn keys() -> &'static [(u16, String)] {
    static KEYS: std::sync::OnceLock<Vec<(u16, String)>> = std::sync::OnceLock::new();
    KEYS.get_or_init(|| {
        let special = [
            (VK_BACK, "Backspace"),
            (VK_TAB, "Tab"),
            (VK_RETURN, "Enter"),
            (VK_ESCAPE, "Esc"),
            (VK_SPACE, "Space"),
            (VK_PRIOR, "Page Up"),
            (VK_NEXT, "Page Down"),
            (VK_END, "End"),
            (VK_HOME, "Home"),
            (VK_LEFT, "Left"),
            (VK_UP, "Up"),
            (VK_RIGHT, "Right"),
            (VK_DOWN, "Down"),
            (VK_INSERT, "Insert"),
            (VK_DELETE, "Delete"),
            (VK_CAPITAL, "Caps Lock"),
            (VK_PAUSE, "Pause"),
            (VK_SNAPSHOT, "Print Screen"),
            (VK_NUMLOCK, "Num Lock"),
            (VK_SCROLL, "Scroll Lock"),
            (VK_MULTIPLY, "Num *"),
            (VK_ADD, "Num +"),
            (VK_SUBTRACT, "Num -"),
            (VK_DECIMAL, "Num ."),
            (VK_DIVIDE, "Num /"),
        ];
        let punctuation = [
            (VK_OEM_1, ";"),
            (VK_OEM_PLUS, "="),
            (VK_OEM_COMMA, ","),
            (VK_OEM_MINUS, "-"),
            (VK_OEM_PERIOD, "."),
            (VK_OEM_2, "/"),
            (VK_OEM_3, "`"),
            (VK_OEM_4, "["),
            (VK_OEM_5, "\\"),
            (VK_OEM_6, "]"),
            (VK_OEM_7, "'"),
            (VK_OEM_102, "OEM 102"),
        ];
        special
            .into_iter()
            .map(|(key, name)| (key, name.to_owned()))
            .chain(
                (VK_0..=VK_9)
                    .chain(VK_A..=VK_Z)
                    .map(|key| (key, (key as u8 as char).to_string())),
            )
            .chain((VK_F1..=VK_F24).map(|key| (key, format!("F{}", key - VK_F1 + 1))))
            .chain((VK_NUMPAD0..=VK_NUMPAD9).map(|key| (key, format!("Num {}", key - VK_NUMPAD0))))
            .chain(
                punctuation
                    .into_iter()
                    .map(|(key, fallback)| (key, local_key_name(key, fallback))),
            )
            .collect()
    })
}

fn local_key_name(key: u16, fallback: &str) -> String {
    let mapped = unsafe { MapVirtualKeyW(u32::from(key), MAPVK_VK_TO_CHAR) };
    char::from_u32(mapped & 0xffff)
        .filter(|&value| !value.is_control())
        .map_or_else(|| fallback.to_owned(), |value| value.to_string())
}

struct Dialog<'a> {
    mapper: &'a Mapper,
    draft: Overrides,
    touched: HashSet<u16>,
    accepted: bool,
}

fn show(owner: HWND, mapper: &Mapper) -> io::Result<Option<(Overrides, HashSet<u16>)>> {
    let controls = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_LISTVIEW_CLASSES,
    };
    if unsafe { InitCommonControlsEx(&controls) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let template = template();
    let dialog = RefCell::new(Dialog {
        mapper,
        draft: mapper.overrides.clone(),
        touched: HashSet::new(),
        accepted: false,
    });
    let result = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
            template.as_ptr().cast(),
            owner,
            Some(dialog_proc),
            (&raw const dialog) as isize,
        )
    };
    if result == -1 {
        return Err(io::Error::last_os_error());
    }
    let dialog = dialog.into_inner();
    Ok(dialog.accepted.then_some((dialog.draft, dialog.touched)))
}

impl Dialog<'_> {
    fn initialize(&self, window: HWND) {
        let list = child(window, COMMANDS);
        send(
            list,
            LVM_SETEXTENDEDLISTVIEWSTYLE,
            0,
            (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize,
        );
        let mut bounds = windows_sys::Win32::Foundation::RECT::default();
        unsafe { GetClientRect(list, &mut bounds) };
        let width = (bounds.right - unsafe { GetSystemMetrics(SM_CXVSCROLL) }).max(120);
        for (index, (label, width)) in [("Command", width * 2 / 3), ("Shortcut", width / 3)]
            .into_iter()
            .enumerate()
        {
            let mut label = wide(&crate::ui_text::tr(label));
            let column = LVCOLUMNW {
                mask: LVCF_TEXT | LVCF_WIDTH,
                cx: width,
                pszText: label.as_mut_ptr(),
                ..Default::default()
            };
            send(list, LVM_INSERTCOLUMNW, index, &raw const column as isize);
        }
        for (_, label) in keys() {
            let label = wide(label);
            send(child(window, KEY), CB_ADDSTRING, 0, label.as_ptr() as isize);
        }
        send(child(window, FILTER), EM_SETLIMITTEXT, 128, 0);
        self.populate(window, None);
        if let Err(error) = self.mapper.effective(&self.draft) {
            status(window, &error.to_string());
        }
    }

    fn populate(&self, window: HWND, preferred: Option<u16>) {
        let filter = control_text(child(window, FILTER)).to_lowercase();
        let list = child(window, COMMANDS);
        send(list, WM_SETREDRAW, 0, 0);
        send(list, LVM_DELETEALLITEMS, 0, 0);
        let mut row = 0;
        let mut selected = 0;
        for command in &self.mapper.commands {
            let binding = self
                .mapper
                .label(command.id, &self.draft)
                .unwrap_or_default();
            if !filter.is_empty()
                && !command.label.to_lowercase().contains(&filter)
                && !binding.to_lowercase().contains(&filter)
            {
                continue;
            }
            let mut label = wide(&command.label);
            let item = LVITEMW {
                mask: LVIF_TEXT | LVIF_PARAM,
                iItem: row,
                pszText: label.as_mut_ptr(),
                lParam: command.id as isize,
                ..Default::default()
            };
            if send(list, LVM_INSERTITEMW, 0, &raw const item as isize) < 0 {
                break;
            }
            let mut label = wide(&binding);
            let item = LVITEMW {
                iSubItem: 1,
                pszText: label.as_mut_ptr(),
                ..Default::default()
            };
            send(
                list,
                LVM_SETITEMTEXTW,
                row as usize,
                &raw const item as isize,
            );
            if preferred == Some(command.id) {
                selected = row;
            }
            row += 1;
        }
        if row > 0 {
            let item = LVITEMW {
                stateMask: LVIS_SELECTED | LVIS_FOCUSED,
                state: LVIS_SELECTED | LVIS_FOCUSED,
                ..Default::default()
            };
            send(
                list,
                LVM_SETITEMSTATE,
                selected as usize,
                &raw const item as isize,
            );
            send(list, LVM_ENSUREVISIBLE, selected as usize, 0);
        }
        send(list, WM_SETREDRAW, 1, 0);
        unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(list, null(), 1) };
        self.load_selection(window);
    }

    fn load_selection(&self, window: HWND) {
        let selected = selected_command(window);
        for id in [KEY, CTRL, ALT, SHIFT, ASSIGN, CLEAR, RESET] {
            unsafe { EnableWindow(child(window, id), selected.is_some() as i32) };
        }
        let binding = selected.and_then(|id| self.mapper.first_binding(id, &self.draft));
        let key = binding
            .and_then(|binding| keys().iter().position(|&(key, _)| key == binding.key))
            .unwrap_or(usize::MAX);
        send(child(window, KEY), CB_SETCURSEL, key, 0);
        let modifiers = binding.map_or(0, |binding| binding.modifiers);
        for (id, flag) in [(CTRL, FCONTROL), (ALT, FALT), (SHIFT, FSHIFT)] {
            let checked = if modifiers & flag == 0 {
                BST_UNCHECKED
            } else {
                BST_CHECKED
            };
            send(child(window, id), BM_SETCHECK, checked as usize, 0);
        }
        status(window, "");
    }

    fn update(&mut self, window: HWND, button: i32) -> io::Result<()> {
        let Some(id) = selected_command(window) else {
            return Ok(());
        };
        let mut draft = self.draft.clone();
        match button {
            ASSIGN => {
                let index = send(child(window, KEY), CB_GETCURSEL, 0, 0);
                let Some(&(key, _)) = keys().get(index as usize) else {
                    return Err(io::Error::other("Select a shortcut key."));
                };
                let modifiers = [(CTRL, FCONTROL), (ALT, FALT), (SHIFT, FSHIFT)]
                    .into_iter()
                    .filter(|&(id, _)| {
                        send(child(window, id), BM_GETCHECK, 0, 0) == BST_CHECKED as isize
                    })
                    .fold(0, |flags, (_, flag)| flags | flag);
                draft.insert(id, Some(Binding { key, modifiers }));
            }
            CLEAR => {
                draft.insert(id, None);
            }
            RESET => {
                draft.remove(&id);
            }
            _ => unreachable!(),
        }
        self.mapper.validate_change(id, &draft)?;
        self.draft = draft;
        self.touched.insert(id);
        self.populate(window, Some(id));
        Ok(())
    }
}

fn child(window: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(window, id) }
}

fn send(window: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}

fn control_text(window: HWND) -> String {
    let capacity = unsafe { GetWindowTextLengthW(window) }.max(0) + 1;
    let mut text = vec![0; capacity as usize];
    let used = unsafe { GetWindowTextW(window, text.as_mut_ptr(), capacity) }.max(0);
    String::from_utf16_lossy(&text[..used as usize])
}

fn status(window: HWND, text: &str) {
    let text = wide(&crate::ui_text::tr(text));
    unsafe { SetWindowTextW(child(window, STATUS), text.as_ptr()) };
}

fn selected_command(window: HWND) -> Option<u16> {
    let list = child(window, COMMANDS);
    let row = send(list, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize);
    if row < 0 {
        return None;
    }
    let mut item = LVITEMW {
        mask: LVIF_PARAM,
        iItem: row as i32,
        ..Default::default()
    };
    if send(list, LVM_GETITEMW, 0, &raw mut item as isize) == 0 {
        return None;
    }
    u16::try_from(item.lParam).ok()
}

unsafe extern "system" fn dialog_proc(
    window: HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, lparam as _) };
        crate::dark_mode::style_dialog(window);
    }
    let state = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const RefCell<Dialog<'_>>;
    let Some(state) = (unsafe { state.as_ref() }) else {
        return 0;
    };
    let Ok(mut dialog) = state.try_borrow_mut() else {
        return 0;
    };
    match message {
        WM_INITDIALOG => dialog.initialize(window),
        WM_COMMAND => {
            let id = (wparam & 0xffff) as i32;
            match id {
                FILTER if (wparam >> 16) as u32 == EN_CHANGE => {
                    dialog.populate(window, selected_command(window));
                }
                FILTER_CLEAR => {
                    unsafe { SetWindowTextW(child(window, FILTER), w!("")) };
                    dialog.populate(window, None);
                    unsafe { SetFocus(child(window, FILTER)) };
                }
                ASSIGN | CLEAR | RESET => {
                    if let Err(error) = dialog.update(window, id) {
                        status(window, &error.to_string());
                    }
                }
                IDOK => match dialog.mapper.effective(&dialog.draft) {
                    Ok(_) => {
                        dialog.accepted = true;
                        unsafe { EndDialog(window, IDOK as isize) };
                    }
                    Err(error) => status(window, &error.to_string()),
                },
                IDCANCEL => {
                    unsafe { EndDialog(window, IDCANCEL as isize) };
                }
                _ => return 0,
            }
        }
        WM_NOTIFY if wparam == COMMANDS as usize && lparam != 0 => {
            let header = unsafe { &*(lparam as *const NMHDR) };
            if header.code != LVN_ITEMCHANGED {
                return 0;
            }
            let change = unsafe { &*(lparam as *const NMLISTVIEW) };
            if (change.uOldState ^ change.uNewState) & LVIS_SELECTED != 0 {
                dialog.load_selection(window);
            }
        }
        WM_CLOSE => {
            unsafe { EndDialog(window, IDCANCEL as isize) };
        }
        _ => return 0,
    }
    1
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn template() -> Vec<u32> {
    use crate::dialog_layout::*;
    const SIZE: [u16; 2] = [384, 258];
    const LIST: u32 = TAB_STOP | WS_BORDER | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS;
    let width = SIZE[0] - 2 * MARGIN;
    let side = SIZE[0] - MARGIN - BUTTON_WIDTH;
    let keys = 192;
    let mut dialog = Template::modal("Shortcut Mapper", SIZE, false);
    dialog
        .control(NO_ID, STATIC, VISIBLE, [MARGIN, MARGIN + LABEL_DROP, 32, LABEL_HEIGHT], "&Filter:")
        .control(FILTER as u16, EDIT, TEXT_FIELD, [42, MARGIN, side - GAP - 42, FIELD_HEIGHT], "")
        .control(FILTER_CLEAR as u16, BUTTON, PUSH, [side, MARGIN, BUTTON_WIDTH, BUTTON_HEIGHT], "Clear &Filter")
        .named(COMMANDS as u16, "SysListView32", LIST, [MARGIN, 26, width, 160], "")
        .control(CTRL as u16, BUTTON, CHECK, [MARGIN, keys + 1, 33, CHECK_HEIGHT], "&Ctrl")
        .control(ALT as u16, BUTTON, CHECK, [47, keys + 1, 32, CHECK_HEIGHT], "&Alt")
        .control(SHIFT as u16, BUTTON, CHECK, [85, keys + 1, 36, CHECK_HEIGHT], "Shi&ft")
        .control(KEY as u16, COMBO_BOX, DROP_LIST, [124, keys, 90, 105], "")
        .control(ASSIGN as u16, BUTTON, PUSH, [side - 2 * (BUTTON_WIDTH + GAP), keys, BUTTON_WIDTH, BUTTON_HEIGHT], "&Assign")
        .control(CLEAR as u16, BUTTON, PUSH, [side - BUTTON_WIDTH - GAP, keys, BUTTON_WIDTH, BUTTON_HEIGHT], "C&lear")
        .control(RESET as u16, BUTTON, PUSH, [side, keys, BUTTON_WIDTH, BUTTON_HEIGHT], "&Reset")
        .control(STATUS as u16, STATIC, VISIBLE, [MARGIN, 210, width, 18], "")
        .commands(SIZE, &[(IDOK as u16, "OK"), (IDCANCEL as u16, "Cancel")]);
    dialog.finish()
}

#[cfg(test)]
mod chosen_shortcut_tests {
    use super::*;

    #[test]
    fn a_chosen_shortcut_wins_over_the_default_of_a_newer_command() {
        let key = |command| ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FSHIFT,
            key: b'P'.into(),
            cmd: command,
        };
        let command = |id| Command { id, label: format!("Command {id}") };
        let mapper = Mapper::new(vec![key(2)], Vec::new(), vec![command(1), command(2)]).unwrap();
        let chosen = Some(Binding::from_accel(&key(1)));
        let mut overrides = Overrides::from([(1, chosen)]);
        assert!(mapper.effective(&overrides).is_err());
        mapper.keep_chosen(&mut overrides);
        assert_eq!(overrides, Overrides::from([(1, chosen), (2, None)]));
        assert_eq!(mapper.effective(&overrides).unwrap().len(), 1);
        // A command that the mapper does not manage takes nothing away.
        let mut overrides = Overrides::from([(9, chosen)]);
        mapper.keep_chosen(&mut overrides);
        assert_eq!(overrides, Overrides::from([(9, chosen)]));
    }
}
