//! Vertical (tategaki) text: punctuation forms and column breaking.

/// The glyph used for `c` in vertical text.
///
/// Punctuation and brackets are replaced by their Unicode vertical presentation forms
/// (U+FE10..U+FE19, U+FE30..U+FE4F) and the long vowel mark by a vertical stroke, so a font
/// without OpenType `vert` support still draws them in the right orientation. Other characters
/// are returned unchanged.
pub fn vertical_form(c: char) -> char {
    match c {
        '、' => '︑',
        '。' => '︒',
        '，' | ',' => '︐',
        '：' | ':' => '︓',
        '；' | ';' => '︔',
        '！' | '!' => '︕',
        '？' | '?' => '︖',
        '…' => '︙',
        '‥' => '︰',
        'ー' | 'ｰ' => '丨',
        '—' | '―' | '－' | '─' => '︱',
        '～' | '〜' | '~' => '≀',
        '（' | '(' => '︵',
        '）' | ')' => '︶',
        '｛' | '{' => '︷',
        '｝' | '}' => '︸',
        '〔' => '︹',
        '〕' => '︺',
        '【' => '︻',
        '】' => '︼',
        '《' => '︽',
        '》' => '︾',
        '〈' => '︿',
        '〉' => '﹀',
        '「' => '﹁',
        '」' => '﹂',
        '『' => '﹃',
        '』' => '﹄',
        '［' | '[' => '﹇',
        '］' | ']' => '﹈',
        other => other,
    }
}

/// `text` with every character passed through [`vertical_form`].
pub fn to_vertical(text: &str) -> String {
    text.chars().map(vertical_form).collect()
}

/// Characters that must not start a column (closing brackets and punctuation). They are pulled
/// up into the end of the previous column instead (burasage, one character at most).
fn is_no_break_before(c: char) -> bool {
    matches!(
        c,
        '、' | '。'
            | '，'
            | '．'
            | ','
            | '.'
            | '！'
            | '？'
            | '!'
            | '?'
            | '」'
            | '』'
            | '）'
            | ')'
            | '】'
            | '〕'
            | '》'
            | '〉'
            | '…'
            | '‥'
            | 'ー'
            | 'ぁ'
            | 'ぃ'
            | 'ぅ'
            | 'ぇ'
            | 'ぉ'
            | 'っ'
            | 'ゃ'
            | 'ゅ'
            | 'ょ'
            | 'ァ'
            | 'ィ'
            | 'ゥ'
            | 'ェ'
            | 'ォ'
            | 'ッ'
            | 'ャ'
            | 'ュ'
            | 'ョ'
    )
}

/// Breaks `text` into columns of at most `per_column` characters (plus one hanging punctuation
/// mark), in reading order (the first column is the rightmost). `\n` forces a new column.
/// Whitespace other than `\n` is kept as a blank cell. Characters are returned as written;
/// apply [`to_vertical`] when drawing.
pub fn vertical_columns(text: &str, per_column: usize) -> Vec<String> {
    let per_column = per_column.max(1);
    let mut columns = Vec::new();
    for paragraph in text.split('\n') {
        let mut current: Vec<char> = Vec::new();
        for c in paragraph.chars() {
            if current.len() >= per_column {
                let hang = current.len() == per_column && is_no_break_before(c);
                if !hang {
                    columns.push(current.drain(..).collect::<String>());
                }
            }
            current.push(c);
        }
        columns.push(current.into_iter().collect());
    }
    // A trailing empty paragraph (text ending in "\n") adds no column.
    while columns.len() > 1 && columns.last().is_some_and(String::is_empty) {
        columns.pop();
    }
    columns
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn punctuation_uses_vertical_forms() {
        assert_eq!(vertical_form('、'), '︑');
        assert_eq!(vertical_form('。'), '︒');
        assert_eq!(vertical_form('ー'), '丨');
        assert_eq!(vertical_form('（'), '︵');
        assert_eq!(vertical_form('）'), '︶');
        assert_eq!(vertical_form('「'), '﹁');
        assert_eq!(vertical_form('」'), '﹂');
        assert_eq!(vertical_form('…'), '︙');
        assert_eq!(vertical_form('！'), '︕');
        assert_eq!(vertical_form('あ'), 'あ');
        assert_eq!(vertical_form('A'), 'A');
        assert_eq!(to_vertical("「えー、はい。」"), "﹁え丨︑はい︒﹂");
    }

    #[test]
    fn columns_break_at_the_capacity() {
        assert_eq!(
            vertical_columns("あいうえおか", 3),
            vec!["あいう", "えおか"]
        );
        assert_eq!(vertical_columns("あいうえ", 3), vec!["あいう", "え"]);
        assert_eq!(vertical_columns("", 3), vec![""]);
    }

    #[test]
    fn newline_starts_a_column() {
        assert_eq!(vertical_columns("あい\nう", 3), vec!["あい", "う"]);
        assert_eq!(vertical_columns("あい\n", 3), vec!["あい"]);
    }

    #[test]
    fn closing_punctuation_hangs_on_the_previous_column() {
        assert_eq!(
            vertical_columns("あいう。えお", 3),
            vec!["あいう。", "えお"]
        );
        // Only one character hangs.
        assert_eq!(
            vertical_columns("あいう。」え", 3),
            vec!["あいう。", "」え"]
        );
    }
}
