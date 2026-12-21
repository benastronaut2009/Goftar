pub const SHORT_PAUSE_MARK: char = '\u{E001}';
pub const LONG_PAUSE_MARK: char = '\u{E002}';

const DIRECT_Q_WORDS: &[&str] = &[
    "آیا", "مگه", "مگر", "چرا", "کجا", "کجاست", "کجایی", "چطور", "چطوره", "چطوری",
    "چگونه", "چقدر", "چنده", "چندتا", "کدام", "کدوم", "کدومش", "کیه", "چیه",
    "چیکار", "کی",
];

const DIRECT_Q_PHRASES: &[&str] = &[
    "چی شد", "چی شده", "چی کار", "چه کسی", "چه طوری", "چند تا",
];

const START_Q_VERBS: &[&str] = &[
    "میشه", "می‌شه", "میتونی", "می‌تونی", "میتونید", "می‌تونید", "میخوای", "می‌خوای",
    "میخواید", "می‌خواید", "داری", "دارید", "هستی", "هستید",
];

const END_Q_TAGS: &[&str] = &[
    "یا نه", "یا خیر", "درسته", "موافقی", "مگه نه",
];

const INDIRECT_OPENERS: &[&str] = &[
    "نمیدونم", "نمی‌دونم", "نمیدانم", "نمی‌دانم", "ببینم", "پرسید", "پرسیدم",
    "فهمیدم", "یادم نیست", "مهم نیست", "معلوم نیست", "هر کجا", "هر چقدر", "هر کی",
];

const TRAILING_FILLERS: &[&str] = &[
    "امم", "اممم", "آآ", "آآآ", "ااا", "چیزه",
];

const INCOMPLETE_LAST_WORDS: &[&str] = &[
    "ولی", "اما", "که", "یا", "پس", "خب", "اگر", "اگه", "یعنی", "مثلا", "مثلاً", "بگذریم", "حالا",
];

const INCOMPLETE_END_PHRASES: &[&str] = &[
    "ولی خب", "البته خب", "چی بگم",
];

pub fn strip_pause_markers(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch == SHORT_PAUSE_MARK || ch == LONG_PAUSE_MARK {
            if !out.ends_with(' ') && !out.is_empty() {
                out.push(' ');
            }
        } else {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

fn ends_with_sentence_punct(s: &str) -> bool {
    let t = s.trim_end();
    t.ends_with('.')
        || t.ends_with('؟')
        || t.ends_with('?')
        || t.ends_with('!')
        || t.ends_with('،')
        || t.ends_with('؛')
        || t.ends_with(':')
        || t.ends_with('\n')
}

fn is_question_clause(clause: &str) -> bool {
    let clean = clause.trim();
    if clean.is_empty() {
        return false;
    }

    let words: Vec<&str> = clean.split_whitespace().collect();
    if words.is_empty() {
        return false;
    }

    for opener in INDIRECT_OPENERS {
        if clean.starts_with(opener) {
            return false;
        }
    }

    if START_Q_VERBS.contains(&words[0]) {
        return true;
    }

    for tag in END_Q_TAGS {
        if clean.ends_with(tag) {
            return true;
        }
    }

    for phrase in DIRECT_Q_PHRASES {
        if clean.contains(phrase) {
            return true;
        }
    }

    for (idx, &w) in words.iter().enumerate() {
        if w == "کی" {
            if idx == 0 || words.len() <= 4 {
                return true;
            }
        } else if DIRECT_Q_WORDS.contains(&w) {
            return true;
        }
    }

    if words.len() <= 3 && matches!(words[words.len() - 1], "خوبی" | "خوبید" | "چطوری" | "چطورید") {
        return true;
    }

    false
}

fn check_trailing_hesitation(clause: &str) -> Option<String> {
    let trimmed = clause.trim();
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    let last_word = *words.last()?;

    if TRAILING_FILLERS.contains(&last_word) {
        if words.len() == 1 {
            return Some("...".to_string());
        }
        let prefix = words[..words.len() - 1].join(" ");
        return Some(format!("{prefix}..."));
    }

    for &phrase in INCOMPLETE_END_PHRASES {
        if trimmed.ends_with(phrase) {
            return Some(format!("{trimmed}..."));
        }
    }

    if INCOMPLETE_LAST_WORDS.contains(&last_word) {
        return Some(format!("{trimmed}..."));
    }

    None
}

pub fn apply_auto_punctuation(input_with_markers: &str) -> String {
    let mut out = String::with_capacity(input_with_markers.len() + 16);
    let mut current_clause = String::new();

    let flush_clause = |clause: &mut String, out: &mut String, is_short_pause: bool| {
        let trimmed = clause.trim();
        if trimmed.is_empty() {
            clause.clear();
            return;
        }

        if ends_with_sentence_punct(trimmed) {
            if !out.is_empty() && !out.ends_with('\n') && !out.ends_with(' ') {
                out.push(' ');
            }
            out.push_str(trimmed);
            clause.clear();
            return;
        }

        // اگر عبارت با تگ سؤالی تمام شده باشد، سؤال اولویت دارد
        let is_end_q_tag = END_Q_TAGS.iter().any(|t| trimmed.ends_with(t));
        if !is_end_q_tag {
            if let Some(ellipsis_ver) = check_trailing_hesitation(trimmed) {
                if !out.is_empty() && !out.ends_with('\n') && !out.ends_with(' ') {
                    out.push(' ');
                }
                out.push_str(&ellipsis_ver);
                clause.clear();
                return;
            }
        }

        let punct = if is_question_clause(trimmed) {
            "؟"
        } else if is_short_pause {
            "،"
        } else {
            "."
        };

        if !out.is_empty() && !out.ends_with('\n') && !out.ends_with(' ') {
            out.push(' ');
        }
        out.push_str(trimmed);
        out.push_str(punct);
        clause.clear();
    };

    let chars: Vec<char> = input_with_markers.chars().collect();
    for (idx, &ch) in chars.iter().enumerate() {
        if ch == SHORT_PAUSE_MARK {
            flush_clause(&mut current_clause, &mut out, true);
        } else if ch == LONG_PAUSE_MARK || ch == '\n' {
            flush_clause(&mut current_clause, &mut out, false);
            if ch == '\n' {
                out.push('\n');
            }
        } else {
            current_clause.push(ch);
            let next_is_alnum_inline = chars
                .get(idx + 1)
                .is_some_and(|c| c.is_ascii_alphanumeric() || ('۰'..='۹').contains(c));
            let prev_is_alnum_inline = idx > 0
                && (chars[idx - 1].is_ascii_alphanumeric() || ('۰'..='۹').contains(&chars[idx - 1]));
            let is_inline_dot = ch == '.' && (prev_is_alnum_inline && next_is_alnum_inline);

            if !is_inline_dot && matches!(ch, '.' | '؟' | '!' | '؛') {
                let t = current_clause.trim().to_string();
                if !out.is_empty() && !out.ends_with('\n') && !out.ends_with(' ') {
                    out.push(' ');
                }
                out.push_str(&t);
                current_clause.clear();
            }
        }
    }

    flush_clause(&mut current_clause, &mut out, false);
    out.trim().to_string()
}