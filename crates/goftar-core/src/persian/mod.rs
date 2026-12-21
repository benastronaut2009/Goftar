pub mod auto_punct;
pub mod numbers;
pub mod orthography;
pub mod self_correct;
pub mod spellcheck;
pub mod punctuation;
pub mod tech_terms;

use auto_punct::{apply_auto_punctuation, strip_pause_markers};
use numbers::convert_spoken_numbers;
use orthography::apply_persian_orthography;
use self_correct::apply_self_correction;
use spellcheck::correct_phonetic_typos;
use punctuation::apply_spoken_punctuation;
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
    pub spoken_punctuation: bool,
    pub auto_punctuate: bool,
    pub spell_check: bool,
    pub self_correction: bool,
    pub custom_terms: Vec<CustomTerm>,
}

impl Default for PersianOptions {
    fn default() -> Self {
        Self {
            english_tech_terms: true,
            convert_numbers: true,
            normalize_half_space: true,
            spoken_punctuation: true,
            auto_punctuate: true,
            spell_check: true,
            self_correction: true,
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

const MI_NON_VERB_EXCEPTIONS: &[&str] = &[
    "میوه", "میوه‌ها", "میز", "میزبان", "میدان", "میدانی", "میلاد", "میلادی",
    "مینا", "میراث", "میزان", "میلیون", "میلیارد", "میلی", "میلی‌متر",
    "میلی‌ثانیه", "میکروفون", "میکرو", "میهمان", "میهمانی", "میتینگ",
    "میگو", "میله", "میکاپ", "میهن", "میعاد", "میثاق", "میکروب", "میلان", "میام", "میاد", "میاره", "میارم", "میاری", "میاریم", "میارید", "میارن", "میان",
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

fn split_joined_mi_prefix(word: &str) -> Option<String> {
    if word.contains('\u{200C}') {
        return None;
    }
    if let Some(rest) = word.strip_prefix("نمی") {
        if rest.chars().count() >= 2 {
            return Some(format!("نمی\u{200C}{rest}"));
        }
    }
    if let Some(rest) = word.strip_prefix("می") {
        if rest.chars().count() >= 2 && !MI_NON_VERB_EXCEPTIONS.contains(&word) {
            return Some(format!("می\u{200C}{rest}"));
        }
    }
    None
}

pub fn apply_half_spaces(tokens: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(tokens.len());
    let mut i = 0;

    while i < tokens.len() {
        let cur = &tokens[i];

        if i + 1 < tokens.len() {
            let next = &tokens[i + 1];

            if (cur == "می" || cur == "نمی") && !is_punct(next) && !is_special_sep(next) {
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
                if !is_punct(prev) && !is_special_sep(prev) {
                    prev.push('\u{200C}');
                    prev.push_str(cur);
                    i += 1;
                    continue;
                }
            }
        }

        // قاعده ه + ای/ام/ات/اش/ایم/اید/اند (مثل: خانه ای -> خانه‌ای، دیده ام -> دیده‌ام)
        if matches!(cur.as_str(), "ای" | "ام" | "ات" | "اش" | "ایم" | "اید" | "اند") {
            if let Some(prev) = out.last_mut() {
                let short_non_join = matches!(prev.as_str(), "به" | "که" | "نه" | "سه" | "ده" | "مه");
                if !short_non_join && prev.ends_with('ه') && prev.chars().count() >= 3 {
                    prev.push('\u{200C}');
                    prev.push_str(cur);
                    i += 1;
                    continue;
                }
            }
        }

        if let Some(fixed) = split_joined_mi_prefix(cur) {
            out.push(fixed);
        } else {
            out.push(cur.clone());
        }
        i += 1;
    }

    out
}

fn is_special_sep(s: &str) -> bool {
    s == "\n" || s == "\u{E001}" || s == "\u{E002}"
}

fn is_punct(s: &str) -> bool {
    s.chars().all(|c| "،,.؟?!:؛()«»-+×÷=%٪".contains(c))
}

fn is_digit_str(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || ('۰'..='۹').contains(&c))
}

fn tokenize_preserving_punct(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut buf = String::new();

    for ch in input.chars() {
        if ch == '\n' || ch == '\u{E001}' || ch == '\u{E002}' {
            if !buf.is_empty() {
                tokens.push(std::mem::take(&mut buf));
            }
            tokens.push(ch.to_string());
        } else if ch.is_whitespace() {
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
    for (idx, tok) in tokens.iter().enumerate() {
        let prev = idx.checked_sub(1).and_then(|p| tokens.get(p));
        let next = tokens.get(idx + 1);

        if is_special_sep(tok) {
            out.push_str(tok);
        } else if out.is_empty()
            || out.ends_with('\n')
            || out.ends_with('\u{E001}')
            || out.ends_with('\u{E002}')
        {
            out.push_str(tok);
        } else if tok == "." && prev.is_some_and(|p| is_digit_str(p)) && next.is_some_and(|n| is_digit_str(n)) {
            // ممیز بین دو رقم بدون فاصله (۰.۱.۶)
            out.push('.');
        } else if is_digit_str(tok) && prev.map(String::as_str) == Some(".") && out.ends_with('.') {
            out.push_str(tok);
        } else if tok == "٪" || "،,.؟?!:؛)»".contains(tok.as_str()) {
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
    let normalized = if opts.self_correction { apply_self_correction(&normalized) } else { normalized };
    let mut tokens = tokenize_preserving_punct(&normalized);

    if opts.spoken_punctuation {
        tokens = apply_spoken_punctuation(&tokens);
    }

    let (custom_applied, locked) = apply_custom_terms(&tokens, &opts.custom_terms);

    if opts.english_tech_terms {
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

    if opts.convert_numbers {
        tokens = convert_spoken_numbers(&tokens);
    }

    if opts.spell_check {
        tokens = apply_persian_orthography(&tokens);
        tokens = correct_phonetic_typos(&tokens);
    }

    if opts.normalize_half_space {
        tokens = apply_half_spaces(&tokens);
    }

    let joined = join_tokens(&tokens);
    if opts.auto_punctuate {
        apply_auto_punctuation(&joined)
    } else {
        strip_pause_markers(&joined)
    }
}

pub fn process_persian_text(input: &str, english_tech_terms: bool) -> String {
    process_persian_with_options(
        input,
        &PersianOptions {
            english_tech_terms,
            auto_punctuate: false,
            ..Default::default()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_self_correction_phrase() {
        let out = process_persian_text("سلام. فردا ساعت ده اصلاً فراموشش کن ساعت یازده میام", true);
        assert_eq!(out, "سلام. ساعت ۱۱ میام");
    }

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
    fn test_decimal_and_math_single_digits() {
        assert_eq!(process_persian_text("صفر ممیز یک ممیز شش", true), "۰.۱.۶");
        assert_eq!(process_persian_text("دو بعلاوه سه مساوی پنج", true), "۲ + ۳ = ۵");
        assert_eq!(process_persian_text("پنج درصد", true), "۵٪");
        assert_eq!(process_persian_text("تا پنج دقیقه دیگه میام", true), "تا پنج دقیقه دیگه میام");
    }

    #[test]
    fn test_layer3_orthography_tanvin_homophones_and_he_ye() {
        assert_eq!(
            process_persian_text("حتما زابطه را در خانه ای که دیده ام بزار", true),
            "حتماً ضابطه را در خانه‌ای که دیده‌ام بذار"
        );
        assert_eq!(
            process_persian_text("نمیزاره گزارش را انجام بدم", true),
            "نمی‌ذاره گزارش را انجام بدم"
        );
        assert_eq!(
            process_persian_text("نود جی اس خوبه", true),
            "Node.js خوبه"
        );
    }

    #[test]
    fn test_joined_mi_and_nemi_half_space() {
        let out = process_persian_text("نمیزاره و مینویسه ولی میوه و میدان خرابه", true);
        assert_eq!(out, "نمی‌ذاره و می‌نویسه ولی میوه و میدان خرابه");
    }

    #[test]
    fn test_separate_tens_not_summed() {
        assert_eq!(process_persian_text("ده بیست سی", true), "۱۰ ۲۰ ۳۰");
        assert_eq!(process_persian_text("ده و بیست و سی", true), "۱۰ و ۲۰ و ۳۰");
        assert_eq!(process_persian_text("62 هزار", true), "۶۲۰۰۰");
    }

    #[test]
    fn test_spoken_punctuation_safe() {
        let out = process_persian_text("سلام ویرگول خوبی علامت سوال نقطه ضعف نداریم نقطه", true);
        assert_eq!(out, "سلام، خوبی؟ نقطه ضعف نداریم.");
    }

    #[test]
    fn test_auto_punctuation_pauses_questions_ellipsis() {
        let opts = PersianOptions {
            auto_punctuate: true,
            ..Default::default()
        };
        assert_eq!(
            process_persian_with_options("سلام\u{E001} امروز هوا خوبه\u{E002} چرا نیومدی", &opts),
            "سلام، امروز هوا خوبه. چرا نیومدی؟"
        );
        assert_eq!(
            process_persian_with_options("نمی دونم چرا اینجوری شد", &opts),
            "نمی‌دونم چرا اینجوری شد."
        );
        assert_eq!(
            process_persian_with_options("میشه فردا بریم", &opts),
            "می‌شه فردا بریم؟"
        );
        assert_eq!(
            process_persian_with_options("من می‌خواستم برم ولی", &opts),
            "من می‌خواستم برم ولی..."
        );
    }
}