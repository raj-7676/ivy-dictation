//! Book 7 - Wording. The only book allowed to swap words: casual speech written cleanly.
//!   S1 Slang -> full words: gonna -> going to, wanna -> want to, gotta -> have to, kinda -> kind of,
//!      sorta -> sort of, dunno -> don't know, cuz / 'cause -> because, imma -> I'm going to.
//!   S2 Fillers-as-words between commas: ", like," and ", you know," are dropped.
//!   S3 "off of" -> "off".
//! Never: grammar "fixes" (they was -> they were), homophone guesses (their -> there), sound-alike guesses
//! (affect/effect), or phrase rewrites ("in order to" -> "to"). Those change what was said and were removed on
//! 2026-10-02. Grammar and Formal are the user's own pick after the paste (rewrite.rs).

use super::{cap_first, core_lower, per_line, split3};

const SLANG: &[(&str, &str)] = &[
    ("gonna", "going to"), ("wanna", "want to"), ("gotta", "have to"), ("kinda", "kind of"), ("sorta", "sort of"),
    ("dunno", "don't know"), ("cuz", "because"), ("'cause", "because"), ("imma", "I'm going to"),
    ("i'ma", "I'm going to"), ("lemme", "let me"), ("gimme", "give me"),
];

pub fn apply(text: &str) -> String {
    per_line(text, |line| {
        let toks: Vec<&str> = line.split_whitespace().collect();
        let mut out: Vec<String> = Vec::new();
        let mut i = 0;
        while i < toks.len() {
            let (l, core, r) = split3(toks[i]);
            let lower = core.to_lowercase().replace('’', "'");
            let next = toks.get(i + 1).map(|n| core_lower(n)).unwrap_or_default();

            // S1 ('cause keeps its apostrophe in the lead part)
            let key = if l.ends_with('\'') && lower == "cause" { "'cause".to_string() } else { lower.clone() };
            if let Some(&(_, full)) = SLANG.iter().find(|(k, _)| *k == key) {
                let lead = if key == "'cause" { &l[..l.len() - 1] } else { l };
                out.push(format!("{lead}{}{r}", match_case(core, full)));
                i += 1;
                continue;
            }
            // S2: ", like," / ", you know," (the comma on the previous word is dropped too)
            let prev_comma = out.last().map_or(false, |p| p.ends_with(','));
            if prev_comma && lower == "like" && r == "," && l.is_empty() {
                out.last_mut().unwrap().pop();
                i += 1;
                continue;
            }
            if prev_comma && lower == "you" && next == "know" && toks[i + 1].ends_with(',') && l.is_empty() {
                out.last_mut().unwrap().pop();
                i += 2;
                continue;
            }
            // S3
            if lower == "off" && r.is_empty() && next == "of" && split3(toks[i + 1]).0.is_empty() {
                out.push(format!("{l}{core}{}", split3(toks[i + 1]).2));
                i += 2;
                continue;
            }
            out.push(toks[i].to_string());
            i += 1;
        }
        out.join(" ")
    })
}

/// "Gonna" -> "Going to", "gonna" -> "going to"; "I'm" keeps its capital I either way.
fn match_case(original: &str, replacement: &str) -> String {
    if original.chars().next().map_or(false, |c| c.is_uppercase()) {
        cap_first(replacement)
    } else {
        replacement.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::apply;

    #[test]
    fn does() {
        assert_eq!(apply("I'm gonna leave cuz I gotta meet them"), "I'm going to leave because I have to meet them");
        assert_eq!(apply("Gonna be late"), "Going to be late");
        assert_eq!(apply("it was, like, really big"), "it was really big");
        assert_eq!(apply("it was, you know, big"), "it was big");
        assert_eq!(apply("take it off of the table"), "take it off the table");
        assert_eq!(apply("dunno yet"), "don't know yet");
    }

    #[test]
    fn must_not_touch() {
        for s in [
            // contractions, chat words, openers and exclamation marks stay
            "Yeah, honestly, I don't know!", "they was talking and he don't know nothing",
            "I like it.", "You know the answer.", "Turn it off.", "We need a kind of map.", "Really?!",
            "The rate is 18 lakhs...", "Email ana@outlook.com about auth_service.py.",
        ] {
            assert_eq!(apply(s), s, "changed {s:?}");
        }
    }

    #[test]
    fn idempotent() {
        let once = apply("Yeah, honestly, I'm gonna say it's, like, done! Dunno, imma check.");
        assert_eq!(apply(&once), once);
    }
}
