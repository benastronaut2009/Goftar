pub mod numbers;
pub mod tech_terms;

use numbers::convert_spoken_numbers;
use serde::{Deserialize, Serialize};
use tech_terms::replace_tech_terms;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CustomTerm {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone)]
pub struct PersianOptions {
    pub english_tech_terms: bool,
    pub convert_numbers: bool,
    pub normalize_half_space: bool,
    pub custom_terms: Vec<CustomTerm>,
}

impl Default for PersianOptions {
    fn default() -> Self {
        Self {
            english_tech_terms: true,
            convert_numbers: true,
            normalize_half_space: true,
            custom_terms: Vec::new(),
        }
    }
}

const COMPOUND_ZWNJ_PAIRS: &[(&str, &str)] = &[
    ("نرم", "افزار"),
    ("سخت", "افزار"),
    ("پایگاه", "داده"),
    ("هوش", "مصنوعی"),
    ("یک", "بار"),
    ("این", "جا"),
    ("آن", "جا"),
    ("همین", "طور"),
    ("همان", "طور"),
];

const PLURAL_SUFFIXES: &[&str] = &["ها", "های", "هایی", "هایش", "هایم", "هایت", "ترین", "تر"];
const CUSTOM_SUFFIXES: &[&str] = &["هایش", "هایم", "هایت", "هایی", "های", "ها", "اش", "ام", "ات", "ش", "م", "ت"];

pub fn normalize_chars(input: &str) -> String {
    input
        .replace('ي', "ی")
        .replace('ك', "ک")
        .replace('ة', "ه")
        .replace('أ', "ا")
        .replace('إ', "ا")
}

fn apply_custom_terms(tokens: &[String], custom_terms: &[CustomTerm]) -> (Vec<String>, Vec<bool>) {
    if custom_terms.is_empty() {
        let len = tokens.len();
        return (tokens.to_vec(), vec![false; len]);
    }

    let mut rules: Vec<(Vec<String>, String)> = custom_terms
        .iter()
        .filter_map(|t| {
            let clean_from = normalize_chars(t.from.trim());
            let clean_to = t.to.trim().to_string();
            if clean_from.is_empty() || clean_to.is_empty() {
                return None;
            }
            let words: Vec<String> = clean_from.split_whitespace().map(|s| s.to_string()).collect();
            if words.is_empty() {
                None
            } else {
                Some((words, clean_to))
            }
        })
        .collect();

    // عبارت‌های طولانی‌تر اولویت بالاتری دارند
    rules.sort_by(|a, b| b.0.len().cmp(&a.0.len()));

    let mut out = Vec::with_capacity(tokens.len());
    let mut locked = Vec::with_capacity(tokens.len());
    let mut i = 0;

    'outer: while i < tokens.len() {
        for (pattern, replacement) in &rules {
            let n = pattern.len();
            if n > 1 && i + n <= tokens.len() && tokens[i..i + n] == pattern[..] {
                out.push(replacement.clone());
                locked.push(true);
                i += n;
                continue 'outer;
            } else if n == 1 {
                let target = &pattern[0];
                if &tokens[i] == target {
                    out.push(replacement.clone());
                    locked.push(true);
                    i += 1;
                    continue 'outer;
                }
                for &suf in CUSTOM_SUFFIXES {
                    if let Some(stem) = tokens[i].strip_suffix(suf) {
                        if stem == target {
                            out.push(format!("{replacement}\u{200C}{suf}"));
                            locked.push(true);
                            i += 1;
                            continue 'outer;
                        }
                    }
                }
            }
        }
        out.push(tokens[i].clone());
        locked.push(false);
        i += 1;
    }

    (out, locked)
}

pub fn apply_half_spaces(tokens: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(tokens.len());
    let mut i = 0;

    while i < tokens.len() {
        let cur = &tokens[i];

        if i + 1 < tokens.len() {
            let next = &tokens[i + 1];

            if (cur == "می" || cur == "نمی") && !is_punct(next) {
                out.push(format!("{cur}\u{200C}{next}"));
                i += 2;
                continue;
            }

            if COMPOUND_ZWNJ_PAIRS.iter().any(|&(a, b)| a == cur && b == next) {
                out.push(format!("{cur}\u{200C}{next}"));
                i += 2;
                continue;
            }
        }

        if PLURAL_SUFFIXES.contains(&cur.as_str()) {
            if let Some(prev) = out.last_mut() {
                if !is_punct(prev) {
                    prev.push('\u{200C}');
                    prev.push_str(cur);
                    i += 1;
                    continue;
                }
            }
        }

        out.push(cur.clone());
        i += 1;
    }

    out
}

fn is_punct(s: &str) -> bool {
    s.chars().all(|c| "،,.؟?!:؛()«»".contains(c))
}

fn tokenize_preserving_punct(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut buf = String::new();

    for ch in input.chars() {
        if ch.is_whitespace() {
            if !buf.is_empty() {
                tokens.push(std::mem::take(&mut buf));
            }
        } else if "،,.؟?!:؛()«»".contains(ch) {
            if !buf.is_empty() {
                tokens.push(std::mem::take(&mut buf));
            }
            tokens.push(ch.to_string());
        } else {
            buf.push(ch);
        }
    }
    if !buf.is_empty() {
        tokens.push(buf);
    }
    tokens
}

fn join_tokens(tokens: &[String]) -> String {
    let mut out = String::new();
    for tok in tokens {
        if out.is_empty() {
            out.push_str(tok);
        } else if "،,.؟?!:؛)".contains(tok.as_str()) {
            out.push_str(tok);
        } else if out.ends_with('(') || out.ends_with('«') {
            out.push_str(tok);
        } else {
            out.push(' ');
            out.push_str(tok);
        }
    }
    out
}

pub fn process_persian_with_options(input: &str, opts: &PersianOptions) -> String {
    let normalized = normalize_chars(input);
    let mut tokens = tokenize_preserving_punct(&normalized);

    if opts.convert_numbers {
        tokens = convert_spoken_numbers(&tokens);
    }

    let (custom_applied, locked) = apply_custom_terms(&tokens, &opts.custom_terms);

    if opts.english_tech_terms {
        // فقط توکن‌هایی که توسط دیکشنری شخصی قفل نشده‌اند به دیکشنری پیش‌فرض بروند
        let mut merged = Vec::with_capacity(custom_applied.len());
        let mut chunk = Vec::new();
        for (tok, is_locked) in custom_applied.into_iter().zip(locked.into_iter()) {
            if is_locked {
                if !chunk.is_empty() {
                    merged.extend(replace_tech_terms(&chunk));
                    chunk.clear();
                }
                merged.push(tok);
            } else {
                chunk.push(tok);
            }
        }
        if !chunk.is_empty() {
            merged.extend(replace_tech_terms(&chunk));
        }
        tokens = merged;
    } else {
        tokens = custom_applied;
    }

    if opts.normalize_half_space {
        tokens = apply_half_spaces(&tokens);
    }

    join_tokens(&tokens)
}

pub fn process_persian_text(input: &str, english_tech_terms: bool) -> String {
    process_persian_with_options(
        input,
        &PersianOptions {
            english_tech_terms,
            ..Default::default()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_real_sentence_with_numbers_and_tech() {
        let input = "سلام، این متن با نرم افزار گفتار درست شده یک دو سه چهار پنج برم داکر رو روی استارت کنه";
        let out = process_persian_text(input, true);
        assert_eq!(
            out,
            "سلام، این متن با نرم‌افزار گفتار درست شده ۱ ۲ ۳ ۴ ۵ برم Docker رو restart کنه"
        );
    }

    #[test]
    fn test_separate_tens_not_summed() {
        assert_eq!(process_persian_text("ده بیست سی", true), "۱۰ ۲۰ ۳۰");
        assert_eq!(process_persian_text("ده و بیست و سی", true), "۱۰ و ۲۰ و ۳۰");
    }

    #[test]
    fn test_compound_numbers_still_work() {
        assert_eq!(
            process_persian_text("من می خواهم بیست و پنج کتاب ها را بخوانم", true),
            "من می‌خواهم ۲۵ کتاب‌ها را بخوانم"
        );
        assert_eq!(process_persian_text("دو هزار و پانصد", true), "۲۵۰۰");
    }

    #[test]
    fn test_single_yek_stays_word() {
        let out = process_persian_text("این یک متن فارسی است", true);
        assert_eq!(out, "این یک متن فارسی است");
    }

    #[test]
    fn test_custom_user_dictionary_with_suffix() {
        let opts = PersianOptions {
            custom_terms: vec![CustomTerm {
                from: "ریحسار".to_string(),
                to: "restart".to_string(),
            }],
            ..Default::default()
        };
        assert_eq!(
            process_persian_with_options("برم داکر رو ریحسار کنم", &opts),
            "برم Docker رو restart کنم"
        );
    }
}