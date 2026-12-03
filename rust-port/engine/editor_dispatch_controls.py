"""Reviewed control-flow extraction for Editor dispatch (offline migration tool).

Generated runtime Rust owns branches, short circuiting and action order. Leaves
are typed ABI field reads/calls; declarations needing lifetimes stay pending.
"""
import re


def matching(text, start):
    opening = text[start]
    closing = {'(': ')', '{': '}', '[': ']'}[opening]
    depth = 1
    quote = None
    escaped = False
    for index in range(start + 1, len(text)):
        char = text[index]
        if quote:
            if escaped:
                escaped = False
            elif char == '\\':
                escaped = True
            elif char == quote:
                quote = None
        elif char in "\"'":
            quote = char
        elif char == opening:
            depth += 1
        elif char == closing:
            depth -= 1
            if depth == 0:
                return index
    raise ValueError('unbalanced expression')


def top_operator(text, operators):
    index = 0
    while index < len(text):
        if text.startswith('::', index) or text.startswith('->', index):
            index += 2
            continue
        if text[index] == '<' and re.search(r'(?:static_cast|reinterpret_cast|dynamic_cast|const_cast|std::min|std::max|std::clamp)\s*$', text[:index]):
            end = text.find('>', index + 1)
            if end < 0:
                raise ValueError('unbalanced template')
            index = end + 1
            continue
        if text[index] in '([{':
            index = matching(text, index) + 1
            continue
        for operator in operators:
            if text.startswith(operator, index):
                return index, operator
        index += 1
    return None


def extract_controls(names, body, operation):
    # Lifetime-bearing and loop bodies are handled in dedicated reviewed groups.
    if re.search(r'\b(?:for|while|switch|try|catch|UndoGroup|SelectionText|const|auto)\b', body) or re.search(r'\b(?:Document|ILoader|Sci::Position|Sci::Line|CaretStyle|Layer|std::string|size_t)\s+[*&\s]*[A-Za-z_]\w*\s*(?:=|\()', body):
        return None
    pending = []

    def op(code):
        pending.append(code)
        return f'@OP{len(pending)-1}@'

    def query(code):
        return f'call({op("return {static_cast<sptr_t>(" + code + "),0};")},0)?.value'

    def expr(text):
        text = text.strip()
        while text.startswith('(') and matching(text, 0) == len(text) - 1:
            text = text[1:-1].strip()
        if text == 'wParam':
            return '(wparam as isize)'
        if text == 'lParam':
            return 'lparam'
        if re.fullmatch(r'-?\d+', text):
            return text + 'isize'
        if text in ('true', 'false'):
            return ('1' if text == 'true' else '0') + 'isize'
        ternary = top_operator(text, ['?'])
        if ternary:
            at, _ = ternary
            tail = text[at+1:]
            colon = top_operator(tail, [':'])
            if not colon:
                raise ValueError('nested or ambiguous ternary')
            return f'(if {condition(text[:at])}{{{expr(tail[:colon[0]])}}}else{{{expr(tail[colon[0]+1:])}}})'
        for operators in (['||'], ['&&'], ['==', '!=', '<=', '>=', '<', '>']):
            found = top_operator(text, operators)
            if found:
                at, operator = found
                left, right = text[:at], text[at+len(operator):]
                # Angle brackets are cast/template syntax, not comparisons.
                if operator in ('&&', '||'):
                    return f'isize::from({condition(left)} {operator} {condition(right)})'
                a, b = expr(left), expr(right)
                # uptr_t follows usual unsigned comparison conversions.
                if left.strip() == 'wParam' or right.strip() == 'wParam' or re.search(r'static_cast<(?:size_t|uptr_t|unsigned[^>]*)>', left + right):
                    a, b = f'({a} as usize)', f'({b} as usize)'
                return f'isize::from({a} {operator} {b})'
        if text.startswith('!') and not text.startswith('!='):
            return f'isize::from(!({condition(text[1:])}))'
        match = re.fullmatch(r'AnyOf\(([^,]+),\s*([^,]+),\s*([^,]+)\)', text)
        if match:
            return f'{{let value={expr(match[1])};isize::from(value=={expr(match[2])}||value=={expr(match[3])})}}'
        match = re.fullmatch(r'ValidAlpha\(([^)]+)\)', text)
        if match:
            return f'{{let value={expr(match[1])};isize::from((0..=255).contains(&value))}}'
        if re.fullmatch(r'vs\.ElementColour\([^()]+\)', text):
            return query('static_cast<bool>('+text+')')
        # Queries are field reads or already migrated typed method invocations.
        return query(text)

    def condition(text):
        return f'({expr(text)})!=0'

    def statement(text, start):
        while start < len(text) and text[start].isspace():
            start += 1
        if start == len(text):
            return '', start
        if text[start] == '{':
            end = matching(text, start)
            return sequence(text[start+1:end]), end+1
        if text.startswith('if', start) and not text[start+2].isalnum():
            begin = text.index('(', start)
            end = matching(text, begin)
            test = condition(text[begin+1:end])
            yes, after = statement(text, end+1)
            while after < len(text) and text[after].isspace():
                after += 1
            no = ''
            if text.startswith('else', after):
                no, after = statement(text, after+4)
                no = 'else{' + no + '}'
            return f'if {test}{{{yes}}}{no}', after
        end = start
        while end < len(text) and text[end] != ';':
            if text[end] in '([{':
                end = matching(text, end)
            end += 1
        if end >= len(text):
            raise ValueError('missing statement separator')
        item = text[start:end].strip()
        if item == 'break':
            return '', end+1
        if item.startswith('return '):
            return 'return Some(' + expr(item[7:]) + ');', end+1
        if item.startswith('PLATFORM_ASSERT('):
            # Preserve existing debug assertion via a native assertion boundary.
            return f'call({op(item+";return {0,0};")},0)?;', end+1
        # Move boolean/ternary assignment calculation to Rust. Enum constructors
        # and primitive numeric conversions are retained at the typed boundary.
        assignment = re.fullmatch(r'([\w.>\-\[\]]+)\s*=\s*(.+)', item, re.S)
        if assignment and re.search(r'\?|!=|==|&&|\|\|', assignment[2]):
            target, value = assignment.groups()
            return f'{{let value={expr(value)};call({op(target+"=static_cast<decltype("+target+")>(argument);return {0,0};")},value)?;}}', end+1
        if '?' in item or '&&' in item or '||' in item:
            raise ValueError('unreviewed computation in action')
        return f'call({op(item+";return {0,0};")},0)?;', end+1

    def sequence(text):
        result = ''
        start = 0
        while start < len(text):
            code, after = statement(text, start)
            if after == start:
                break
            result += code
            start = after
        return result

    try:
        result = sequence(body)
    except (ValueError, IndexError):
        return None
    # Resolve operations only after the entire body has been reviewed/accepted.
    for index, code in enumerate(pending):
        result = result.replace(f'@OP{index}@', str(operation(code)))
    return result
