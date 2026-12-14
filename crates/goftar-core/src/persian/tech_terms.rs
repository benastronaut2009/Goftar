const PHRASES: &[(&[&str], &str)] = &[
    (&["وی", "اس", "کد"], "VS Code"),
    (&["جی", "تی", "ای"], "GTA"),
    (&["ای", "پی", "آی"], "API"),
    (&["اچ", "تی", "ام", "ال"], "HTML"),
    (&["سی", "اس", "اس"], "CSS"),
    (&["داکر", "کامپوز"], "Docker Compose"),
    (&["گیت", "هاب"], "GitHub"),
    (&["گیت", "لب"], "GitLab"),
    (&["نود", "جی", "اس"], "Node.js"),
    (&["روی", "استارت"], "restart"),
    (&["ری", "استارت"], "restart"),
    (&["ری", "استبد"], "restart"),
    (&["ری", "اکت"], "React"),
    (&["تایپ", "اسکریپت"], "TypeScript"),
    (&["جاوا", "اسکریپت"], "JavaScript"),
    (&["اس", "کیو", "ال"], "SQL"),
    (&["ال", "ال", "ام"], "LLM"),
    (&["جی", "پی", "یو"], "GPU"),
    (&["سی", "پی", "یو"], "CPU"),
];

const SINGLE_TERMS: &[(&str, &str)] = &[
    ("داکر", "Docker"),
    ("ریستارت", "restart"),
    ("ری‌استارت", "restart"),
    ("گیت‌هاب", "GitHub"),
    ("گیتهاب", "GitHub"),
    ("گیتلب", "GitLab"),
    ("گیت", "Git"),
    ("ای‌پی‌آی", "API"),
    ("پایتون", "Python"),
    ("تایپ‌اسکریپت", "TypeScript"),
    ("جاوااسکریپت", "JavaScript"),
    ("ری‌اکت", "React"),
    ("تائوری", "Tauri"),
    ("کامیت", "commit"),
    ("پوش", "push"),
    ("پول", "pull"),
    ("مرج", "merge"),
    ("برنچ", "branch"),
    ("دیپلوی", "deploy"),
    ("سرور", "server"),
    ("لوکال", "local"),
    ("لینوکس", "Linux"),
    ("ویندوز", "Windows"),
    ("اندروید", "Android"),
    ("آیفون", "iPhone"),
    ("کوبرنتیز", "Kubernetes"),
    ("دیتابیس", "database"),
    ("بک‌اند", "backend"),
    ("فرانت‌اند", "frontend"),
    ("ویسپر", "Whisper"),
    ("ولکان", "Vulkan"),
    ("جیسون", "JSON"),
    ("میتینگ", "meeting"),
    ("دیتا", "data"),
];

const PERSIAN_SUFFIXES: &[&str] = &[
    "هایش", "هایم", "هایت", "هایی", "های", "ها", "اش", "ام", "ات", "ش", "م", "ت",
];

fn lookup_single(word: &str) -> Option<&'static str> {
    SINGLE_TERMS
        .iter()
        .find(|&&(k, _)| k == word)
        .map(|&(_, v)| v)
}

fn match_single_with_suffix(word: &str) -> Option<String> {
    if let Some(en) = lookup_single(word) {
        return Some(en.to_string());
    }
    for &suf in PERSIAN_SUFFIXES {
        if let Some(stem) = word.strip_suffix(suf) {
            if let Some(en) = lookup_single(stem) {
                return Some(format!("{en}\u{200C}{suf}"));
            }
        }
    }
    None
}

pub fn replace_tech_terms(tokens: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;

    'outer: while i < tokens.len() {
        for &(pattern, replacement) in PHRASES {
            let n = pattern.len();
            if i + n <= tokens.len() {
                let mut matched = true;
                for k in 0..n {
                    if tokens[i + k] != pattern[k] {
                        matched = false;
                        break;
                    }
                }
                if matched {
                    out.push(replacement.to_string());
                    i += n;
                    continue 'outer;
                }
            }
        }

        if let Some(replaced) = match_single_with_suffix(&tokens[i]) {
            out.push(replaced);
        } else {
            out.push(tokens[i].clone());
        }
        i += 1;
    }

    out
}