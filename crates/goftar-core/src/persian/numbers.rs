fn persian_or_ascii_digit_to_u64(ch: char) -> Option<u64> {
    if ch.is_ascii_digit() {
        Some((ch as u8 - b'0') as u64)
    } else if ('۰'..='۹').contains(&ch) {
        Some((ch as u32 - '۰' as u32) as u64)
    } else {
        None
    }
}

fn parse_integer_token(w: &str) -> Option<u64> {
    if w.is_empty() {
        return None;
    }
    let mut val: u64 = 0;
    for ch in w.chars() {
        let d = persian_or_ascii_digit_to_u64(ch)?;
        val = val.checked_mul(10)?.checked_add(d)?;
    }
    Some(val)
}

fn is_numeric_output_token(w: &str) -> bool {
    !w.is_empty() && w.chars().all(|c| persian_or_ascii_digit_to_u64(c).is_some())
}

fn single_digit_val(w: &str) -> Option<u64> {
    match w {
        "صفر" => Some(0),
        "یک" => Some(1),
        "دو" => Some(2),
        "سه" => Some(3),
        "چهار" => Some(4),
        "پنج" => Some(5),
        "شش" | "شیش" => Some(6),
        "هفت" => Some(7),
        "هشت" => Some(8),
        "نه" => Some(9),
        _ => None,
    }
}

fn compound_word_val_and_tier(w: &str) -> Option<(u64, u8)> {
    if let Some(d) = single_digit_val(w) {
        return Some((d, 0));
    }
    match w {
        "ده" => Some((10, 1)),
        "یازده" => Some((11, 1)),
        "دوازده" => Some((12, 1)),
        "سیزده" => Some((13, 1)),
        "چهارده" => Some((14, 1)),
        "پانزده" | "پونزده" => Some((15, 1)),
        "شانزده" | "شونزده" => Some((16, 1)),
        "هفده" | "هیفده" => Some((17, 1)),
        "هجده" | "هیجده" => Some((18, 1)),
        "نوزده" => Some((19, 1)),
        "بیست" => Some((20, 2)),
        "سی" => Some((30, 2)),
        "چهل" => Some((40, 2)),
        "پنجاه" => Some((50, 2)),
        "شصت" => Some((60, 2)),
        "هفتاد" => Some((70, 2)),
        "هشتاد" => Some((80, 2)),
        "نود" => Some((90, 2)),
        "صد" | "یکصد" => Some((100, 3)),
        "دویست" => Some((200, 3)),
        "سیصد" => Some((300, 3)),
        "چهارصد" => Some((400, 3)),
        "پانصد" | "پونصد" => Some((500, 3)),
        "ششصد" => Some((600, 3)),
        "هفتصد" => Some((700, 3)),
        "هشتصد" => Some((800, 3)),
        "نهصد" => Some((900, 3)),
        _ => None,
    }
}

fn multiplier_val(w: &str) -> Option<u64> {
    match w {
        "هزار" => Some(1_000),
        "میلیون" => Some(1_000_000),
        "میلیارد" => Some(1_000_000_000),
        _ => None,
    }
}

fn any_number_word_ahead(tokens: &[String], idx: usize) -> bool {
    tokens
        .get(idx)
        .is_some_and(|w| parse_integer_token(w).is_some() || compound_word_val_and_tier(w).is_some() || multiplier_val(w).is_some())
}

/// تشخیص عملگرهای ریاضی و ممیز در موقعیت idx
fn math_op_at(tokens: &[String], idx: usize, prev_was_number: bool) -> Option<(&'static str, usize)> {
    let cur = tokens.get(idx)?.as_str();
    let next_is_num = any_number_word_ahead(tokens, idx + 1);

    match cur {
        "ممیز" | "ممیزه" if prev_was_number || next_is_num => Some((".", 1)),
        "بعلاوه" | "به‌علاوه" => Some(("+", 1)),
        "به" if tokens.get(idx + 1).map(String::as_str) == Some("علاوه") => Some(("+", 2)),
        "جمع" if prev_was_number && next_is_num => Some(("+", 1)),
        "منهای" => Some(("-", 1)),
        "منفی" if prev_was_number && next_is_num => Some(("-", 1)),
        "ضربدر" => Some(("×", 1)),
        "ضرب" if tokens.get(idx + 1).map(String::as_str) == Some("در") => Some(("×", 2)),
        "تقسیم" if tokens.get(idx + 1).map(String::as_str) == Some("بر") => Some(("÷", 2)),
        "مساوی" | "مساویه" if prev_was_number => Some(("=", 1)),
        "درصد" if prev_was_number => Some(("٪", 1)),
        _ => None,
    }
}

fn is_math_symbol(s: &str) -> bool {
    matches!(s, "." | "+" | "-" | "×" | "÷" | "=" | "٪")
}

pub fn to_persian_digits(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '0'..='9' => char::from_u32('۰' as u32 + (c as u32 - '0' as u32)).unwrap_or(c),
            _ => c,
        })
        .collect()
}

pub fn convert_spoken_numbers(tokens: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(tokens.len());
    let mut i = 0;

    while i < tokens.len() {
        let prev_is_num = out.last().is_some_and(|w| is_numeric_output_token(w));
        let prev_is_math = out.last().is_some_and(|w| is_math_symbol(w) && w != "٪");

        // ۰) عملگرهای ریاضی و ممیز
        if let Some((sym, step)) = math_op_at(tokens, i, prev_is_num) {
            // حالت خاص عدد اعشاری پیوسته بدون فاصله (۰ + . + ۱ -> بعداً در join بهم می‌چسبد)
            out.push(sym.to_string());
            i += step;
            continue;
        }

        // ۱) دنباله حداقل ۲ رقم حروفی پشت‌سرهم (مثل: یک دو سه -> ۱ ۲ ۳)
        if single_digit_val(&tokens[i]).is_some() {
            let mut j = i;
            while j < tokens.len() && single_digit_val(&tokens[j]).is_some() {
                j += 1;
            }
            if j - i >= 2 {
                for tok in &tokens[i..j] {
                    let d = single_digit_val(tok).unwrap();
                    out.push(to_persian_digits(&d.to_string()));
                }
                i = j;
                continue;
            }

            // ۱-ب) تک‌رقم در کنار ممیز یا عملگر ریاضی/درصد (مثل: صفر ممیز پنج -> ۰.۵)
            let next_is_math = math_op_at(tokens, i + 1, true).is_some();
            if prev_is_math || next_is_math {
                let d = single_digit_val(&tokens[i]).unwrap();
                out.push(to_persian_digits(&d.to_string()));
                i += 1;
                continue;
            }
        }

        // ۲) عدد رقمی + ضریب (مثل: "62 هزار" -> "۶۲۰۰۰")
        if let Some(num_val) = parse_integer_token(&tokens[i]) {
            if i + 1 < tokens.len() && multiplier_val(&tokens[i + 1]).is_some() {
                let mut total: u64 = 0;
                let mut current: u64 = num_val;
                let mut last_mult = u64::MAX;
                let mut last_tier: Option<u8> = None;
                let mut j = i + 1;

                while j < tokens.len() {
                    let w = tokens[j].as_str();
                    if w == "و" && j + 1 < tokens.len() {
                        let nw = tokens[j + 1].as_str();
                        let ok = parse_integer_token(nw).is_some()
                            || compound_word_val_and_tier(nw)
                                .is_some_and(|(_, t)| last_tier.is_none_or(|pt| t < pt))
                            || multiplier_val(nw).is_some_and(|m| m < last_mult && current == 0);
                        if ok {
                            j += 1;
                            continue;
                        } else {
                            break;
                        }
                    }
                    if let Some(m) = multiplier_val(w) {
                        if m >= last_mult {
                            break;
                        }
                        if current == 0 {
                            current = 1;
                        }
                        total += current * m;
                        current = 0;
                        last_mult = m;
                        last_tier = None;
                        j += 1;
                    } else if let Some(nv) = parse_integer_token(w) {
                        if last_tier.is_some() || current > 0 || nv >= last_mult {
                            break;
                        }
                        current += nv;
                        last_tier = Some(0);
                        j += 1;
                    } else if let Some((v, tier)) = compound_word_val_and_tier(w) {
                        if last_tier.is_some_and(|pt| tier >= pt) {
                            break;
                        }
                        current += v;
                        last_tier = Some(tier);
                        j += 1;
                    } else {
                        break;
                    }
                }

                out.push(to_persian_digits(&(total + current).to_string()));
                i = j;
                continue;
            } else {
                out.push(to_persian_digits(&tokens[i]));
                i += 1;
                continue;
            }
        }

        // ۳) اعداد ترکیبی حروفی با بررسی نزولی بودن مرتبه مکانی
        let is_compound_start = compound_word_val_and_tier(&tokens[i]).is_some_and(|(_, t)| t >= 1)
            || multiplier_val(&tokens[i]).is_some()
            || (single_digit_val(&tokens[i]).is_some()
                && i + 1 < tokens.len()
                && multiplier_val(&tokens[i + 1]).is_some());

        if is_compound_start {
            let mut total: u64 = 0;
            let mut current: u64 = 0;
            let mut last_tier: Option<u8> = None;
            let mut last_mult: u64 = u64::MAX;
            let mut j = i;

            while j < tokens.len() {
                let w = tokens[j].as_str();

                if w == "و" && j + 1 < tokens.len() {
                    let next_w = tokens[j + 1].as_str();
                    let next_valid_val = compound_word_val_and_tier(next_w)
                        .is_some_and(|(_, t)| last_tier.is_none_or(|pt| t < pt));
                    let next_valid_mult =
                        multiplier_val(next_w).is_some_and(|m| m < last_mult && current == 0);
                    if next_valid_val || next_valid_mult {
                        j += 1;
                        continue;
                    } else {
                        break;
                    }
                }

                if let Some((v, tier)) = compound_word_val_and_tier(w) {
                    if last_tier.is_some_and(|pt| tier >= pt) {
                        break;
                    }
                    if last_tier == Some(2) && tier != 0 {
                        break;
                    }
                    current += v;
                    last_tier = Some(tier);
                    j += 1;
                } else if let Some(m) = multiplier_val(w) {
                    if m >= last_mult {
                        break;
                    }
                    if current == 0 {
                        current = 1;
                    }
                    total += current * m;
                    current = 0;
                    last_tier = None;
                    last_mult = m;
                    j += 1;
                } else {
                    break;
                }
            }

            if j > i {
                let final_val = total + current;
                out.push(to_persian_digits(&final_val.to_string()));
                i = j;
                continue;
            }
        }

        out.push(to_persian_digits(&tokens[i]));
        i += 1;
    }

    out
}