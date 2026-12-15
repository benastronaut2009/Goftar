const MULTI_WORD_PUNCT: &[(&[&str], &str)] = &[
    (&["نقطه", "سر", "خط"], ".\n"),
    (&["نقطه", "ویرگول"], "؛"),
    (&["سر", "خط"], "\n"),
    (&["خط", "جدید"], "\n"),
    (&["علامت", "سوال"], "؟"),
    (&["علامت", "سؤال"], "؟"),
    (&["علامت", "تعجب"], "!"),
    (&["دو", "نقطه"], ":"),
    (&["خط", "تیره"], "-"),
    (&["پرانتز", "باز"], "("),
    (&["پرانتز", "بسته"], ")"),
    (&["گیومه", "باز"], "«"),
    (&["گیومه", "بسته"], "»"),
    (&["نقطه", "بذار"], "."),
    (&["پایان", "جمله"], "."),
];

const NOGHTEH_PREV_BLOCKERS: &[&str] = &[
    "یک", "یه", "این", "آن", "اون", "همون", "توی", "در", "از", "به", "هر",
];

const NOGHTEH_NEXT_BLOCKERS: &[&str] = &[
    "ضعف", "قوت", "نظر", "عطف", "شروع", "پایان", "آغاز", "مقابل", "اوج", "مشترک", "کور", "اصلی", "مهم", "چین", "تلاقی",
];

pub fn apply_spoken_punctuation(tokens: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;

    'outer: while i < tokens.len() {
        for &(pattern, punct) in MULTI_WORD_PUNCT {
            let n = pattern.len();
            if i + n <= tokens.len() {
                let mut ok = true;
                for k in 0..n {
                    if tokens[i + k] != pattern[k] {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    if punct == ".\n" {
                        out.push(".".to_string());
                        out.push("\n".to_string());
                    } else {
                        out.push(punct.to_string());
                    }
                    i += n;
                    continue 'outer;
                }
            }
        }

        let cur = tokens[i].as_str();
        if cur == "ویرگول" || cur == "کاما" {
            out.push("،".to_string());
            i += 1;
            continue;
        }

        if cur == "نقطه" {
            let prev_blocked = i > 0 && NOGHTEH_PREV_BLOCKERS.contains(&tokens[i - 1].as_str());
            let next_blocked = i + 1 < tokens.len() && NOGHTEH_NEXT_BLOCKERS.contains(&tokens[i + 1].as_str());
            if !prev_blocked && !next_blocked {
                out.push(".".to_string());
                i += 1;
                continue;
            }
        }

        out.push(tokens[i].clone());
        i += 1;
    }

    out
}