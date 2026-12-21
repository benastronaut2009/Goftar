const CANCEL_PHRASES: &[&str] = &[
    "اصلاً فراموشش کن",
    "اصلا فراموشش کن",
    "فراموشش کن",
    "نه ولش کن",
    "اصلاً ولش کن",
    "اصلا ولش کن",
    "ولش کن",
    "بیخیالش شو",
    "بی‌خیالش شو",
    "بیخیال شو",
    "اینو خط بزن",
    "اینو پاکش کن",
    "نه ببخشید",
];

/// اگر کاربر وسط جمله نظرش عوض شود و عبارت لغو بگوید، عبارت قبلی آن جمله حذف می‌شود
pub fn apply_self_correction(input: &str) -> String {
    let mut current = input.to_string();

    loop {
        let mut earliest: Option<(usize, usize)> = None;
        for phrase in CANCEL_PHRASES {
            if let Some(pos) = current.find(phrase) {
                match earliest {
                    None => earliest = Some((pos, phrase.len())),
                    Some((best_pos, _)) if pos < best_pos => earliest = Some((pos, phrase.len())),
                    _ => {}
                }
            }
        }

        let Some((pos, len)) = earliest else {
            break;
        };

        let before = &current[..pos];
        let after = current[pos + len..]
            .trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '،' | '.' | ',' | '!' | '؟' | ':'));

        // برگرد به ابتدای همین جمله (بعد از آخرین نقطه/سوال/تعجب/خط جدید)
        let keep_prefix = before
            .rfind(['.', '؟', '!', '\n'])
            .map(|idx| {
                let ch_len = before[idx..].chars().next().map_or(1, |c| c.len_utf8());
                before[..idx + ch_len].trim_end()
            })
            .unwrap_or("");

        current = if keep_prefix.is_empty() {
            after.to_string()
        } else if after.is_empty() {
            keep_prefix.to_string()
        } else {
            format!("{keep_prefix} {after}")
        };
    }

    current.trim().to_string()
}