//! Fold-child lookup including lazy level fallback and progressive styling.
//! Native operations run between Rust steps, retaining original native unwinding.
const WHITE: isize = 0x1000;
const NUMBER: isize = 0x0fff;

#[repr(C)]
pub struct Frame {
    input: isize,
    output: isize,
    last_line: isize,
    max_line: isize,
    level_start: isize,
    child: isize,
    budget: isize,
    need: isize,
    stage: u32,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_document_last_child_control(
    frame: *mut Frame,
    parent: isize,
    last_line: isize,
) -> u32 {
    let f = unsafe { &mut *frame };
    macro_rules! action {
        ($stage:expr, $operation:expr, $input:expr) => {{
            f.stage = $stage;
            f.input = $input;
            return $operation;
        }};
    }
    loop {
        match f.stage {
            0 => action!(1, 1, 0),
            1 if f.output != 0 => action!(2, 2, 0),
            1 => action!(2, 3, parent),
            2 => {
                f.level_start = f.output & NUMBER;
                action!(3, 4, 0);
            }
            3 => {
                f.max_line = f.output - 1;
                f.last_line = if last_line == -1 {
                    f.max_line
                } else {
                    f.max_line.min(last_line)
                };
                f.child = parent;
                f.budget = 1;
                f.stage = 4;
            }
            4 if f.child < f.max_line => action!(5, 5, f.child + 2),
            4 => f.stage = 11,
            5 => {
                f.need = f.output;
                action!(6, 6, 0);
            }
            6 if f.need > f.output => action!(7, 5, f.child + f.budget + 1),
            6 => f.stage = 9,
            7 => action!(8, 7, f.output),
            8 => {
                f.budget += (f.budget / 5).max(1);
                f.stage = 9;
            }
            9 => action!(10, 3, f.child + 1),
            10 if f.output & WHITE == 0 && f.level_start >= f.output & NUMBER => f.stage = 11,
            10 if f.child >= f.last_line => action!(12, 3, f.child),
            10 => {
                f.child += 1;
                f.stage = 4;
            }
            12 if f.output & WHITE == 0 => f.stage = 11,
            12 => {
                f.child += 1;
                f.stage = 4;
            }
            11 if f.child > parent => action!(13, 3, f.child + 1),
            11 => {
                f.output = f.child;
                return 0;
            }
            13 if f.level_start > f.output & NUMBER => action!(14, 3, f.child),
            13 => {
                f.output = f.child;
                return 0;
            }
            14 => {
                if f.output & WHITE != 0 {
                    f.child -= 1;
                }
                f.output = f.child;
                return 0;
            }
            _ => {
                f.output = f.child;
                return 0;
            }
        }
    }
}
