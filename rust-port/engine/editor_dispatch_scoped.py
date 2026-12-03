"""Lifetime-preserving typed storage bridges for migrated dispatch controllers."""


class Scoped:
    def __init__(self):
        self.operations = []
        self.fields = []

    def op(self, body):
        index = len(self.operations)
        self.operations.append(f'case {index}:{{{body}}}')
        return index

    def q(self, value, argument='0'):
        return f'call({self.op("return {static_cast<sptr_t>("+value+"),0};")},{argument})?.value'

    def a(self, body, argument='0'):
        return f'call({self.op(body+";return {0,0};")},{argument})?;'

    def field(self, kind, name):
        self.fields.append(f'{kind} {name}{{}};')
        return 'local.' + name

    def store(self, name, value):
        return self.a(f'{name}=static_cast<decltype({name})>(argument)', value)

    def result(self, value):
        return f'return Some(Response{{value:{value},returned:1}});'


def scoped_controller(name):
    s = Scoped()
    q, a, r = s.q, s.a, s.result
    done = 'Some(Response::default())'
    code = None
    if name == 'GetText':
        code = 'if lparam==0{' + r(q('pdoc->Length()')) + '}'
        code += 'let length=(wparam as isize).min(' + q('pdoc->Length()') + ');'
        code += a("pdoc->GetCharRange(CharPtrFromSPtr(lParam),0,argument)", 'length')
        code += a("CharPtrFromSPtr(lParam)[argument]='\\0'", 'length') + r('length')
    elif name in ('GetTextRange', 'GetTextRangeFull', 'GetStyledText', 'GetStyledTextFull'):
        kind = 'TextRangeFull' if name.endswith('Full') else 'TextRange'
        operation = 'GetStyledText' if name.startswith('GetStyled') else 'GetTextRange'
        pointer = f'static_cast<{kind}*>(PtrFromSPtr(lParam))'
        code = 'if lparam==0{'+r('0')+'}'
        code += r(q(f'{operation}({pointer}->lpstrText,{pointer}->chrg.cpMin,{pointer}->chrg.cpMax)'))
    elif name in ('SetText', 'ReplaceRectangular', 'ReplaceSel'):
        undo = s.field('std::optional<UndoGroup>', 'undo')
        if name != 'ReplaceRectangular':
            code = 'if lparam==0{' + r('0') + '}'
        else:
            code = ''
        code += a(undo + '.emplace(pdoc)')
        if name == 'SetText':
            code += a('pdoc->DeleteChars(0,pdoc->Length())') + a('SetEmptySelection(0)')
            code += a('pdoc->InsertString(0,ConstCharPtrFromSPtr(lParam),strlen(ConstCharPtrFromSPtr(lParam)))') + r('1')
        elif name == 'ReplaceRectangular':
            code += 'if ' + q('sel.Empty()') + '==0{' + a('ClearSelection()') + '}'
            code += a('InsertPasteShape(std::string_view(ConstCharPtrFromSPtr(lParam),PositionFromUPtr(wParam)),PasteShape::rectangular)') + done
        else:
            code += a('ClearSelection()')
            code += 'let inserted=' + q('pdoc->InsertString(sel.MainCaret(),ConstCharPtrFromSPtr(lParam),strlen(ConstCharPtrFromSPtr(lParam)))') + ';'
            code += 'let caret=' + q('sel.MainCaret()') + ';'
            code += a('SetEmptySelection(argument)', 'caret.wrapping_add(inserted)')
            code += a('SetLastXChosen()') + a('EnsureCaretVisible()') + done
    elif name in ('GetLine', 'GetCurLine'):
        start = s.field('Sci::Position', 'start')
        if name == 'GetLine':
            code = 'let start=' + q('pdoc->LineStart(LineFromUPtr(wParam))') + ';'
            code += 'let end=' + q('pdoc->LineStart(LineFromUPtr(wParam+1))') + ';'
        else:
            code = 'let line=' + q('pdoc->SciLineFromPosition(sel.MainCaret())') + ';'
            code += 'let start=' + q('pdoc->LineStart(argument)', 'line') + ';'
            code += 'let end=' + q('pdoc->LineStart(argument)', 'line.wrapping_add(1)') + ';'
        code += 'let span=end.wrapping_sub(start);if lparam==0{' + r('span') + '}'
        code += s.store(start, 'start')
        code += 'let length=' + ('span' if name == 'GetLine' else '(span as usize).min(wparam) as isize') + ';'
        code += a(f'pdoc->GetCharRange(CharPtrFromSPtr(lParam),{start},argument)', 'length')
        if name == 'GetCurLine':
            code += a("CharPtrFromSPtr(lParam)[argument]='\\0'", 'length')
            code += r(q('sel.MainCaret()') + '.wrapping_sub(start)')
        else:
            code += r('length')
    elif name == 'SetSel':
        start, end = s.field('Sci::Position', 'start'), s.field('Sci::Position', 'end')
        code = 'let mut start=wparam as isize;let mut end=lparam;'
        code += 'if end<0{end=' + q('pdoc->Length()') + ';}if start<0{start=end;}'
        code += s.store(start, 'start') + s.store(end, 'end')
        code += a(f'InvalidateSelection(SelectionRange({start},{end}))') + a('sel.Clear()')
        code += a('sel.selType=Selection::SelTypes::stream') + a(f'SetSelection({end},{start})') + a('EnsureCaretVisible()') + done
    elif name in ('SetSelectionStart', 'SetSelectionEnd'):
        value = 'let position=wparam as isize;'
        if name == 'SetSelectionStart':
            value += 'let caret='+q('sel.MainCaret()')+';'
            position = s.field('Sci::Position', 'position')
            code = value+s.store(position, 'position')+a('SetSelection(argument,'+position+')', 'caret.max(position)')+done
        else:
            value += 'let anchor='+q('sel.MainAnchor()')+';'
            position = s.field('Sci::Position', 'position')
            code = value+s.store(position, 'position')+a('SetSelection('+position+',argument)', 'anchor.min(position)')+done
    elif name == 'SetCaretWidth':
        code = 'let width='+q('static_cast<int>(wParam)')+';'+a('SetAppearance(vs.caret.width,static_cast<int>(argument))', 'width.clamp(0,20)')+done
    elif name == 'GetSelText':
        text = s.field('std::optional<SelectionText>', 'selected')
        code = a(text+'.emplace()') + a('CopySelectionRange(&*'+text+')')
        code += 'if lparam!=0{let length=' + q(text+'->Length()') + ';if length!=0{'
        code += a('memcpy(CharPtrFromSPtr(lParam),'+text+'->Data(),argument)', 'length') + '}'
        code += a("CharPtrFromSPtr(lParam)[argument]='\\0'", 'length') + '}' + r(q(text+'->Length()'))
    elif name in ('PositionRelative', 'PositionRelativeCodeUnits'):
        method = 'GetRelativePosition' if name == 'PositionRelative' else 'GetRelativePositionUTF16'
        code = 'let position=' + q('pdoc->'+method+'(PositionFromUPtr(wParam),lParam)') + ';'
        code += 'let length=' + q('pdoc->Length()') + ';' + r('position.clamp(0,length)')
    elif name in ('PointXFromPosition', 'PointYFromPosition'):
        point = s.field('Point', 'point')
        code = 'if lparam<0{' + r('0') + '}' + a(point+'=LocationFromPosition(lParam)')
        if name == 'PointYFromPosition':
            code += r(q('static_cast<int>('+point+'.y)'))
        else:
            code += 'let x=' + q('static_cast<int>('+point+'.x)') + ';let start=' + q('vs.textStart') + ';let width=' + q('vs.fixedColumnWidth') + ';'
            code += r('x.wrapping_sub(start).wrapping_add(width)')
    elif name == 'AddText':
        code = 'if lparam==0{' + r('0') + '}let inserted=' + q('pdoc->InsertString(CurrentPosition(),ConstCharPtrFromSPtr(lParam),PositionFromUPtr(wParam))') + ';'
        code += 'let caret=' + q('sel.MainCaret()') + ';' + a('SetEmptySelection(argument)', 'caret.wrapping_add(inserted)') + r('0')
    elif name == 'InsertText':
        code = 'if lparam==0{' + r('0') + '}let mut position=wparam as isize;if position == -1{position=' + q('CurrentPosition()') + ';}'
        code += a('pdoc->CheckPosition(argument)', 'position') + 'let mut current=' + q('CurrentPosition()') + ';'
        code += 'let inserted=' + q('pdoc->InsertString(argument,ConstCharPtrFromSPtr(lParam),strlen(ConstCharPtrFromSPtr(lParam)))', 'position') + ';'
        code += 'if current>position{current=current.wrapping_add(inserted);}' + a('SetEmptySelection(argument)', 'current') + r('0')
    elif name in ('ClearTabStops', 'AddTabStop'):
        call = 'view.ClearTabstops(LineFromUPtr(wParam))' if name == 'ClearTabStops' else 'view.AddTabstop(LineFromUPtr(wParam),static_cast<int>(lParam))'
        code = 'if ' + q(call) + '!=0{' + a('const DocModification modification(ModificationFlags::ChangeTabStops,0,0,0,nullptr,LineFromUPtr(wParam));NotifyModified(pdoc,modification,nullptr)') + '}' + done
    elif name == 'MarkerAdd':
        code = r(q('pdoc->AddMark(LineFromUPtr(wParam),static_cast<int>(lParam))'))
    elif name == 'MarkerPrevious':
        code = 'let mut line=wparam as isize;while line>=0{let marks=' + q('GetMark(argument)', 'line') + ';if marks&lparam!=0{' + r('line') + '}line-=1;}' + r('-1')
    elif name in ('SetCaretLineBackAlpha', 'SetSelAlpha'):
        code = 'let layer=if ' + q('static_cast<Alpha>(wParam)') + '==' + q('static_cast<int>(Alpha::NoAlpha)') + '{' + q('static_cast<int>(Layer::Base)') + '}else{' + q('static_cast<int>(Layer::OverText)') + '};'
        if name == 'SetCaretLineBackAlpha':
            code += a('vs.caretLine.layer=static_cast<Layer>(argument)', 'layer')
            code += 'if ' + q('vs.ElementColour(Element::CaretLineBack).has_value()') + '!=0{' + a('vs.SetElementAlpha(Element::CaretLineBack,static_cast<int>(wParam))') + '}'
        else:
            code += 'if ' + q('static_cast<int>(vs.selection.layer)') + '!=layer{' + a('vs.selection.layer=static_cast<Layer>(argument)', 'layer') + a('UpdateBaseElements()') + '}'
            for element in ('SelectionBack', 'SelectionAdditionalBack', 'SelectionSecondaryBack', 'SelectionInactiveBack'):
                code += a(f'vs.SetElementAlpha(Element::{element},static_cast<int>(wParam))')
        code += a('InvalidateStyleRedraw()') + done
    elif name == 'SetFoldLevel':
        code = 'let previous=' + q('pdoc->SetLevel(LineFromUPtr(wParam),static_cast<int>(lParam))') + ';if previous!=' + q('static_cast<int>(lParam)') + '{' + a('RedrawSelMargin()') + '}' + r('previous')
    elif name == 'SetCaretStyle':
        code = 'let mut style=' + q('static_cast<int>(static_cast<CaretStyle>(wParam))') + ';if style>' + q('static_cast<int>(CaretStyle::Block|CaretStyle::OverstrikeBlock|CaretStyle::Curses|CaretStyle::BlockAfter)') + '{style=' + q('static_cast<int>(CaretStyle::Line)') + ';}'
        code += a('SetAppearance(vs.caret.style,static_cast<CaretStyle>(argument))', 'style') + done
    elif name == 'GetMultiEdgeColumn':
        code = 'if wparam>=' + q('vs.theMultiEdge.size()') + ' as usize{' + r('-1') + '}' + r(q('vs.theMultiEdge[wParam].column'))
    elif name == 'GetSelectionMode':
        code = 'let selection=' + q('static_cast<int>(sel.selType)') + ';'
        for kind in ('stream', 'rectangle', 'lines', 'thin'):
            target = kind.capitalize()
            code += 'if selection==' + q('static_cast<int>(Selection::SelTypes::'+kind+')') + '{' + r(q('static_cast<int>(SelectionMode::'+target+')')) + '}'
        code += r(q('static_cast<int>(SelectionMode::Stream)'))
    elif name in ('CreateDocument', 'CreateLoader'):
        document = s.field('Document*', 'document')
        code = a(document+'=new Document(static_cast<DocumentOption>(lParam))')
        code += a(document+'->AddRef()') + a(document+'->Allocate(PositionFromUPtr(wParam))')
        if name == 'CreateLoader':
            code += a(document+'->SetUndoCollection(false)')
        code += a('pcs=ContractionStateCreate(pdoc->IsLarge())')
        expression = document+'->AsDocumentEditable()' if name == 'CreateDocument' else 'static_cast<ILoader*>('+document+')'
        code += r(q('SPtrFromPtr('+expression+')'))
    elif name in ('GetLineSelStartPosition', 'GetLineSelEndPosition'):
        segment = s.field('std::optional<SelectionSegment>', 'segment')
        portion = s.field('SelectionSegment', 'portion')
        code = a(segment+'.emplace(pdoc->LineStart(LineFromUPtr(wParam)),pdoc->LineEnd(LineFromUPtr(wParam)))')
        code += 'let mut index=0usize;while index<'+q('sel.Count()')+' as usize{'
        code += a(portion+'=sel.Range(static_cast<size_t>(argument)).Intersect(*'+segment+')', 'index as isize')
        code += 'if '+q(portion+'.start.IsValid()')+'!=0{'
        code += 'if '+q('static_cast<int>(iMessage)')+'=='+q('static_cast<int>(Message::GetLineSelStartPosition)')+'{'+r(q(portion+'.start.Position()'))+'}'+r(q(portion+'.end.Position()'))+'}index+=1;}'
        code += r(q('Sci::invalidPosition'))
    elif name in ('GetRepresentation', 'GetRepresentationAppearance', 'GetRepresentationColour'):
        representation = s.field('const Representation*', 'representation')
        code = a(representation+'=reprs->RepresentationFromCharacter(ConstCharPtrFromUPtr(wParam))')
        code += 'if ' + q('reinterpret_cast<intptr_t>('+representation+')') + '!=0{'
        result = {'GetRepresentation':'StringResult(lParam,'+representation+'->stringRep.c_str())', 'GetRepresentationAppearance':'static_cast<sptr_t>('+representation+'->appearance)', 'GetRepresentationColour':representation+'->colour.AsInteger()'}[name]
        code += r(q(result)) + '}' + r('0')
    elif name in ('GetTargetText', 'GetUndoActionText', 'GetSelectionSerialized'):
        kind, expression = {'GetTargetText':('std::string','RangeText(targetRange.start.Position(),targetRange.end.Position())'), 'GetUndoActionText':('std::string_view','pdoc->UndoActionText(static_cast<int>(wParam))'), 'GetSelectionSerialized':('std::string','sel.ToString()')}[name]
        text = s.field('std::optional<'+kind+'>', 'text')
        code = a(text+'.emplace('+expression+')') + r(q('BytesResult(lParam,*'+text+')'))
    elif name.startswith(('MarginGet', 'AnnotationGet', 'EOLAnnotationGet')):
        kind = 'Margin' if name.startswith('Margin') else ('EOLAnnotation' if name.startswith('EOL') else 'Annotation')
        styled = s.field('std::optional<StyledText>', 'styled')
        code = a(styled+'.emplace(pdoc->'+kind+'StyledText(LineFromUPtr(wParam)))')
        if name.endswith('Styles'):
            expression = 'BytesResult(lParam,'+styled+'->styles,'+styled+'->length)'
        elif name.endswith('Style'):
            expression = styled+'->style'
        else:
            expression = 'BytesResult(lParam,'+styled+'->AsView())'
        code += r(q(expression))
    if code is None:
        return None
    return s, code
