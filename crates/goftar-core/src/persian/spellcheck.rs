use std::collections::HashMap;
use std::sync::OnceLock;

const FA_FREQ_RAW: &str = include_str!("../../assets/fa_freq.txt");

struct SpellIndex {
    freq_map: HashMap<&'static str, u32>,
    phonetic_buckets: HashMap<String, Vec<(&'static str, u32)>>,
}

static SPELL_INDEX: OnceLock<SpellIndex> = OnceLock::new();

fn phonetic_skeleton(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    for ch in word.chars() {
        let mapped = match ch {
            'ذ' | 'ض' | 'ظ' => 'ز',
            'ث' | 'ص' => 'س',
            'ط' => 'ت',
            'غ' => 'ق',
            'ح' => 'ه',
            'أ' | 'إ' | 'آ' => 'ا',
            'ة' => 'ه',
            'ي' => 'ی',
            'ك' => 'ک',
            other => other,
        };
        out.push(mapped);
    }
    out
}

fn index() -> &'static SpellIndex {
    SPELL_INDEX.get_or_init(|| {
        let mut freq_map = HashMap::with_capacity(36_000);
        let mut phonetic_buckets: HashMap<String, Vec<(&'static str, u32)>> =
            HashMap::with_capacity(28_000);

        for line in FA_FREQ_RAW.lines() {
            let mut parts = line.split_whitespace();
            let Some(word) = parts.next() else { continue };
            let freq = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(1);
            if word.chars().count() < 3 {
                continue;
            }
            freq_map.entry(word).and_modify(|e| {
                if freq > *e {
                    *e = freq;
                }
            }).or_insert(freq);

            let sk = phonetic_skeleton(word);
            phonetic_buckets.entry(sk).or_default().push((word, freq));
        }

        for list in phonetic_buckets.values_mut() {
            list.sort_by(|a, b| b.1.cmp(&a.1));
        }

        SpellIndex {
            freq_map,
            phonetic_buckets,
        }
    })
}

const INFLECTION_SUFFIXES: &[&str] = &[
    "هایش", "هایم", "هایت", "هایی", "های", "ها", "ترین", "تر",
    "یم", "ید", "ند", "ام", "ات", "اش", "م", "ت", "ش", "ی",
];

fn is_pure_persian_word(w: &str) -> bool {
    w.chars().count() >= 4
        && !w.contains('\u{200C}')
        && w.chars().all(|c| ('\u{0600}'..='\u{06FF}').contains(&c))
}

fn is_known_or_inflected(idx: &SpellIndex, w: &str) -> bool {
    if idx.freq_map.contains_key(w) {
        return true;
    }
    for &suf in INFLECTION_SUFFIXES {
        if let Some(stem) = w.strip_suffix(suf) {
            if stem.chars().count() >= 3 && idx.freq_map.contains_key(stem) {
                return true;
            }
        }
    }
    // پیشوندهای می/نمی/بی/نا اگر ریشه معتبر دارند
    for pref in ["می", "نمی", "بی", "نا"] {
        if let Some(rest) = w.strip_prefix(pref) {
            if rest.chars().count() >= 3 && idx.freq_map.contains_key(rest) {
                return true;
            }
        }
    }
    false
}

pub fn correct_phonetic_typos(tokens: &[String]) -> Vec<String> {
    let idx = index();
    let mut out = Vec::with_capacity(tokens.len());

    for tok in tokens {
        let w = tok.as_str();
        if !is_pure_persian_word(w) || is_known_or_inflected(idx, w) {
            out.push(tok.clone());
            continue;
        }

        let sk = phonetic_skeleton(w);
        if let Some(candidates) = idx.phonetic_buckets.get(&sk) {
            if let Some(&(best_word, best_freq)) = candidates.first() {
                // فقط اگر کلمه معتبر جایگزین فراوانی قابل قبولی در زبان فارسی داشته باشد
                if best_freq >= 5 {
                    out.push(best_word.to_string());
                    continue;
                }
            }
        }

        out.push(tok.clone());
    }

    out
}