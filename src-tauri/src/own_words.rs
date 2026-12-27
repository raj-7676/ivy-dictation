//! The user's own words: the dictionary (names, jargon and spellings Ivy was taught) and the snippets.
//!
//! The speech model is told the dictionary before it writes (`lite::instruction`) and gets most of it right by itself. Left for
//! here are capitals, and near misses such as "Flexit" for "Flexyt". Law 3 of the rule books holds: when in doubt, leave it as
//! spoken. Until 0.4.0 whatever looked or sounded a little like a taught word became that word: with 107 of them in the
//! dictionary, "option" was "Notion", "cash" was "Yash", "Windows 10" was "Windows 11" and varun@ was arun@ (2026-12-27).

use crate::rewrite::english;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// So common that a capital decides what is meant ("it" or "IT", "will" or "Will"), and the speech model has heard which.
const COMMON: usize = 2100;

fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}')
}

/// "Yash" in "Yash's".
fn whose(word: &str) -> Option<&str> {
    word.strip_suffix('s')?.strip_suffix(is_apostrophe).filter(|name| !name.is_empty())
}

/// Where the words are: runs of letters and digits with the apostrophes inside them ("Node.js" is two, "don't" one), and "&".
fn runs(text: &str) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut open = false;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let inside = c.is_alphanumeric() || open && is_apostrophe(c) && chars.peek().is_some_and(|(_, n)| n.is_alphanumeric());
        match out.last_mut() {
            Some(last) if inside && open => last.1 = i + c.len_utf8(),
            _ if inside || c == '&' => out.push((i, i + c.len_utf8())),
            _ => {}
        }
        open = inside;
    }
    out
}

/// What is compared: small letters and digits only, without accents, "&" as "and".
fn key(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    for c in word.chars().flat_map(char::to_lowercase) {
        match c {
            '&' => out.push_str("and"),
            'à'..='å' | 'ā' | 'ă' | 'ą' => out.push('a'),
            'ç' | 'ć' | 'č' => out.push('c'),
            'è'..='ë' | 'ē' | 'ę' | 'ě' => out.push('e'),
            'ì'..='ï' | 'ī' | 'ı' => out.push('i'),
            'ł' => out.push('l'),
            'ñ' | 'ń' | 'ň' => out.push('n'),
            'ò'..='ö' | 'ø' | 'ō' | 'ő' => out.push('o'),
            'ś' | 'š' | 'ş' => out.push('s'),
            'ù'..='ü' | 'ū' | 'ů' | 'ű' => out.push('u'),
            'ý' | 'ÿ' => out.push('y'),
            'ź' | 'ż' | 'ž' => out.push('z'),
            c if c.is_alphanumeric() => out.push(c),
            _ => {}
        }
    }
    out
}

fn levenshtein(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (above + 1).min(row[j] + 1).min(diagonal + usize::from(x != *y));
            diagonal = above;
        }
    }
    row[b.len()]
}

/// How a `key` sounds, roughly, after Metaphone: its consonants, with those that speech models mix up as one ("v" and "w", soft
/// "c" and "s", "ph" and "f"), the first vowel ("lattes" is not "lettuce") and the vowel it ends on ("Anna" is not "Anne").
fn sound(key: &str) -> String {
    let all: Vec<char> = key.chars().filter(|c| c.is_alphabetic()).collect();
    let vowel = |i: usize| all.get(i).is_some_and(|c| "aeiou".contains(*c));
    // "y" is a vowel, but not in "Anya" and "Yash".
    let is_vowel = |i: usize| vowel(i) || all.get(i) == Some(&'y') && !(vowel(i + 1) && (i == 0 || !vowel(i - 1)));
    let end = all.len() - usize::from(all.len() > 2 && all.last() == Some(&'h') && is_vowel(all.len() - 2)); // Sarah
    let silent = matches!(all[..], ['k' | 'g' | 'p', 'n', ..] | ['w', 'r', ..] | ['p', 's', ..]);
    let mut out = String::with_capacity(end);
    let mut had_vowel = false;
    let mut i = usize::from(silent);
    while i < end {
        let start = i;
        if is_vowel(i) {
            while i < end && is_vowel(i) {
                i += 1;
            }
            if !std::mem::replace(&mut had_vowel, true) {
                out.push(all[start].to_ascii_uppercase());
            } else if i == end && all[start..end] != ['e'] {
                out.push(if matches!(all[end - 1], 'y' | 'e') { 'i' } else { all[end - 1] });
            }
            continue;
        }
        let next = all.get(i + 1).copied().unwrap_or(' ');
        let soft = matches!(next, 'e' | 'i' | 'y');
        let (codes, letters) = match (all[i], next) {
            ('c', 'h') | ('s', 'h') => ("S", 2),
            ('c' | 'k', 'k') => ("K", 2),
            ('c', _) if soft => ("S", 1),
            ('c' | 'k' | 'q', _) => ("K", 1),
            ('d', 'g') => ("J", 2),
            ('g', 'h') => (if i == 0 { "G" } else { "" }, 2),
            ('g', _) if soft => ("J", 1),
            ('j', _) => ("J", 1),
            ('h', _) => (if i == 0 { "H" } else { "" }, 1),
            ('p', 'h') => ("F", 2),
            ('t', 'h') => ("T", 2),
            ('v' | 'w', _) => ("V", 1),
            ('x', _) => ("KS", 1),
            ('s' | 'z', _) => ("S", 1),
            ('y', _) => ("Y", 1),
            ('b', _) => ("B", 1),
            ('d', _) => ("D", 1),
            ('f', _) => ("F", 1),
            ('g', _) => ("G", 1),
            ('l', _) => ("L", 1),
            ('m', _) => ("M", 1),
            ('n', _) => ("N", 1),
            ('p', _) => ("P", 1),
            ('r', _) => ("R", 1),
            ('t', _) => ("T", 1),
            _ => ("", 1),
        };
        for c in codes.chars().filter(|c| !out.ends_with(*c)).collect::<Vec<_>>() {
            out.push(c);
        }
        i += letters;
    }
    out
}

/// A word or phrase of the dictionary.
struct Taught<'a> {
    text: &'a str,
    key: String,
    letters: usize,
    sound: String,
    /// The keys of its words.
    words: Vec<String>,
}

impl<'a> Taught<'a> {
    /// None for "C++", ".NET", "@raj" and the like: without its signs, "C++" is every "c". The speech model is still told about them.
    fn new(text: &'a str) -> Option<Self> {
        let text = text.trim();
        let plain = text.starts_with(char::is_alphanumeric) && text.chars().all(|c| c.is_alphanumeric() || is_apostrophe(c) || " .-&/".contains(c));
        let text = text.trim_end_matches(|c: char| !c.is_alphanumeric()); // "Dr."
        let words: Vec<String> = runs(text).iter().map(|&(a, b)| key(&text[a..b])).collect();
        let key = words.concat();
        (plain && !key.is_empty()).then(|| Taught { text, letters: key.chars().count(), sound: sound(&key), words, key })
    }
}

/// A word that was said.
struct Said<'a> {
    text: &'a str,
    key: String,
    /// In English word lists; 1 is the commonest.
    rank: Option<usize>,
    /// Written like a name: a capital that isn't the start of a sentence.
    named: bool,
}

impl Said<'_> {
    /// An ordinary word, and written as one.
    fn ordinary(&self) -> bool {
        self.rank.is_some() && !self.named
    }
}

fn digits(s: &str) -> impl Iterator<Item = char> + '_ {
    s.chars().filter(char::is_ascii_digit)
}

/// How far what was said is from a taught word (its sound, its letters); None when it's something else.
fn near(said: &[Said], whole: &str, whole_sound: &str, t: &Taught) -> Option<(usize, usize)> {
    let letters = whole.chars().count();
    if t.letters < 4 || letters.abs_diff(t.letters) > t.letters / 2 || !digits(whole).eq(digits(&t.key)) {
        return None; // "Windows 10" is not "Windows 11"
    }
    let aligned = said.len() == t.words.len();
    if t.text.contains('.') && said.last().map(|s| &s.key) != t.words.last() || whose(t.text).is_some() {
        return None; // glow.com is not glow.co, and "McDonald's" must not become "McDonald's's"
    }
    // Only what differs counts: "code.js" is no misheard "Node.js", because "code" is a word.
    let mut other = said.iter().enumerate().filter(|(i, s)| !aligned || s.key != t.words[*i]).map(|(_, s)| s);
    if other.clone().all(Said::ordinary) {
        return None;
    }
    if whole_sound == t.sound {
        let differ = levenshtein(whole, &t.key);
        // Short, and small where a name is taught: Hindi "mera" is not "Meera".
        let name = letters > 5 || said.iter().any(|s| s.named) || !t.text.contains(char::is_uppercase);
        return (name && differ <= (t.letters / 2).max(2)).then_some((0, differ));
    }
    // Further off only for what isn't a word or a known name at all.
    if t.letters < 6 || letters.abs_diff(t.letters) > 2.max(t.letters / 6) || other.any(|s| s.rank.is_some()) {
        return None;
    }
    let sounds = levenshtein(whole_sound, &t.sound);
    let most = if sounds == 1 && whole_sound.len().min(t.sound.len()) >= 5 { t.letters * 55 / 100 } else { t.letters / 6 };
    let differ = levenshtein(whole, &t.key);
    (differ <= most).then_some((sounds, differ))
}

/// A taught word as it's written here: capitals of its own stay ("PostgreSQL"), others follow the sentence.
fn cased(said: &[Said], t: &Taught) -> String {
    if t.text.chars().zip(t.text.chars().skip(1)).any(|(a, b)| a.is_alphanumeric() && b.is_uppercase()) {
        return t.text.to_string();
    }
    let mut out = String::with_capacity(t.text.len());
    let mut copied = 0;
    for (i, (a, b)) in runs(t.text).into_iter().enumerate() {
        let (word, model) = (&t.text[a..b], if said.len() == t.words.len() { said[i].text } else { said[0].text });
        out.push_str(&t.text[copied..a]);
        let mut capitals = model.chars().filter(|c| c.is_alphabetic()).map(char::is_uppercase);
        let first = capitals.next().unwrap_or(false);
        let mut rest = capitals.peekable();
        if first && rest.peek().is_some() && rest.all(|c| c) {
            out.push_str(&word.to_uppercase());
        } else if first {
            out.push_str(&crate::rulebooks::cap_first(word));
        } else {
            out.push_str(word);
        }
        copied = b;
    }
    out + &t.text[copied..]
}

/// Every dictation, and every Grammar and Formal version of one, goes through here.
pub fn apply_dictionary(text: &str, dictionary: &[String]) -> String {
    let taught: Vec<Taught> = dictionary.iter().filter_map(|d| Taught::new(d)).collect();
    if taught.is_empty() || text.trim().is_empty() {
        return text.to_string();
    }
    let exact: HashMap<&str, &Taught> = taught.iter().map(|t| (t.key.as_str(), t)).collect();
    let longest = taught.iter().map(|t| t.words.len()).max().unwrap_or(1).max(3);
    let mut spans = runs(text);
    // An address is a matter of single letters: nothing in it is touched.
    let address = |a: usize| {
        let around = [text[..a].rsplit(char::is_whitespace).next(), text[a..].split(char::is_whitespace).next()];
        around.iter().flatten().any(|t| t.contains('@') || t.contains("://"))
    };
    spans.retain(|&(a, _)| !address(a));
    let words: Vec<Said> = spans
        .iter_mut()
        .map(|(a, b)| {
            // "Yash's" is Yash, and the rest stays. "Wendy's" is a name of its own if it was taught.
            let whole = &text[*a..*b];
            let word = whose(whole).filter(|_| !exact.contains_key(key(whole).as_str())).unwrap_or(whole);
            *b = *a + word.len();
            let key = key(word);
            let before = text[..*a].trim_end_matches([' ', '"', '\'', '(', '\u{201c}', '\u{2018}']);
            let starts = before.is_empty() || before.ends_with(['.', '!', '?', ':', '\n', '\u{2022}', '-']) && *a > before.len();
            let named = word.starts_with(char::is_uppercase) && !starts || word.chars().skip(1).any(char::is_uppercase);
            let short_form = word.contains(is_apostrophe).then_some(usize::MAX); // "don't"
            Said { text: word, rank: short_form.or_else(|| english().get(key.as_str()).copied()), key, named }
        })
        .collect();

    let mut known: HashMap<String, Option<usize>> = HashMap::new(); // most words come more than once
    let mut out = String::with_capacity(text.len());
    let (mut copied, mut i) = (0, 0);
    'words: while i < words.len() {
        // "hare krishna" before "krishna"
        for n in (1..=longest.min(words.len() - i)).rev() {
            let said = &words[i..i + n];
            let gaps = || (i..i + n - 1).map(|w| &text[spans[w].1..spans[w + 1].0]);
            if !gaps().all(|g| matches!(g, "" | " " | "-" | "." | "/")) {
                continue; // not across a comma or the end of a sentence
            }
            let whole: String = said.iter().map(|s| s.key.as_str()).collect();
            let ordinary = said.iter().all(Said::ordinary);
            let same = |t: &Taught| text[spans[i].0..spans[i + n - 1].1].to_lowercase() == t.text.to_lowercase();
            let hit = match exact.get(whole.as_str()) {
                // "linked in" is not always LinkedIn; "zero DHA" is Zerodha, and "e-mail" email.
                Some(t) if n > t.words.len() && ordinary && gaps().any(|g| g != "-") => None,
                Some(t) if n == 1 && same(t) && said[0].rank.is_some_and(|r| r <= COMMON) => None,
                // "resume the work" is no résumé
                Some(t) if n == 1 && t.words.len() == 1 && ordinary && !same(t) && said[0].text.starts_with(char::is_lowercase) => None,
                Some(t) => Some(*t),
                None if ordinary => None,
                None => {
                    let id = format!("{n}{}{whole}", said.iter().map(|s| if s.named { 'N' } else { 'n' }).collect::<String>());
                    let best = *known.entry(id).or_insert_with(|| {
                        let heard = sound(&whole);
                        let fits = taught.iter().enumerate().filter(|(_, t)| n <= t.words.len());
                        fits.filter_map(|(at, t)| near(said, &whole, &heard, t).map(|far| (far, at))).min().map(|(_, at)| at)
                    });
                    best.map(|at| &taught[at])
                }
            };
            if let Some(t) = hit {
                out.push_str(&text[copied..spans[i].0]);
                out.push_str(&cased(said, t));
                copied = spans[i + n - 1].1;
                i += n;
                continue 'words;
            }
        }
        i += 1;
    }
    out + &text[copied..]
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Snippet {
    pub trigger: String,
    pub text: String,
}

/// Only the letters and digits, so that "My e-mail." is "my email", "my Wi-Fi password" is "my wifi password" and "address
/// two" is "address 2".
pub fn snippet_key(s: &str) -> String {
    const SMALL: [&str; 13] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    let word = |&(a, b): &(usize, usize)| key(&s[a..b]);
    runs(s).iter().map(word).map(|w| SMALL.iter().position(|n| *n == w).map_or(w, |n| n.to_string())).collect()
}

/// Swaps each trigger for its saved text anywhere in the dictation (Yash, 2026-10-07: "send it to my mail" must work). Whole
/// words only; the Dictionary page asks for triggers nobody says by accident. A dictation that is only the trigger becomes
/// exactly the saved text.
pub fn apply_snippets(text: &str, snippets: &[Snippet]) -> String {
    let saved: HashMap<String, &str> = snippets.iter().map(|s| (snippet_key(&s.trigger), s.text.as_str())).filter(|(k, _)| !k.is_empty()).collect();
    if let Some(body) = saved.get(&snippet_key(text)) {
        return body.to_string();
    }
    let longest = saved.keys().map(String::len).max().unwrap_or(0);
    let words = runs(text);
    let keys: Vec<String> = words.iter().map(|&(a, b)| snippet_key(&text[a..b])).collect();
    let mut out = String::with_capacity(text.len());
    let (mut copied, mut i) = (0, 0);
    while i < words.len() {
        // The longest trigger wins: "my email address" before "my email".
        let mut so_far = String::new();
        let mut hit = None;
        for (j, k) in keys.iter().enumerate().skip(i) {
            so_far.push_str(k);
            if so_far.len() > longest {
                break;
            }
            hit = saved.get(&so_far).map(|body| (j, *body)).or(hit);
        }
        if let Some((j, body)) = hit {
            out.push_str(&text[copied..words[i].0]);
            out.push_str(body);
            copied = words[j].1;
            i = j;
        }
        i += 1;
    }
    out + &text[copied..]
}

const SENTENCE_END: [char; 3] = ['.', '!', '?'];

/// Grammar and Formal leave saved texts as they are: each one in `text` becomes a name that the rewrite model has to keep
/// (`is_literal` in rewrite.rs), followed by the full stop that the saved text ends on, so that the next sentence starts well.
/// Returns what the names stand for, for `show_snippets`.
pub fn hide_snippets<'a>(text: &str, snippets: &'a [Snippet]) -> (String, Vec<&'a str>) {
    let mut saved: Vec<&str> = snippets.iter().map(|s| s.text.trim()).filter(|t| !t.is_empty()).collect();
    saved.sort_by_key(|t| std::cmp::Reverse(t.len()));
    let (mut out, mut hidden) = (text.to_string(), Vec::new());
    for body in saved {
        let mut from = 0;
        while let Some(at) = out[from..].find(body).map(|i| i + from) {
            let end = at + body.len();
            let letter = |c: char| c.is_alphanumeric() || c == '_';
            if out[..at].ends_with(letter) || out[end..].starts_with(letter) {
                from = at + body.chars().next().map_or(1, char::len_utf8);
                continue; // inside a longer word
            }
            hidden.push(body);
            let name = format!("snippet_{}{}", hidden.len(), if body.ends_with(SENTENCE_END) { &body[body.len() - 1..] } else { "" });
            out.replace_range(at..end, &name);
            from = at + name.len();
        }
    }
    (out, hidden)
}

/// Puts the saved texts back.
pub fn show_snippets(text: &str, hidden: &[&str]) -> String {
    let mut out = text.to_string();
    for (i, body) in hidden.iter().enumerate().rev() {
        let name = format!("snippet_{}", i + 1);
        let mut from = 0;
        // "Snippet_1" at the start of a sentence
        while let Some(at) = out[from..].to_ascii_lowercase().find(&name).map(|i| i + from) {
            let mut end = at + name.len();
            if body.ends_with(SENTENCE_END) && out[end..].starts_with(['.', '!', '?', ',', ';', ':']) {
                end += 1;
            }
            out.replace_range(at..end, body);
            from = at + body.len();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(dictionary: &[&str], text: &str) -> String {
        apply_dictionary(text, &dictionary.iter().map(|d| d.to_string()).collect::<Vec<_>>())
    }

    /// (dictionary, what the speech model wrote, what Ivy writes)
    #[track_caller]
    fn check(cases: &[(&[&str], &str, &str)]) {
        for (dictionary, text, wanted) in cases {
            assert_eq!(with(dictionary, text), *wanted, "{dictionary:?}: {text:?}");
            assert_eq!(with(dictionary, wanted), *wanted, "a second time: {wanted:?}");
        }
    }

    #[test]
    fn near_misses_become_the_taught_word() {
        check(&[
            (&["flexyt"], "Send the FlexIt build, Flexit is ready.", "Send the Flexyt build, Flexyt is ready."),
            (&["flexyt"], "I like flexit's look.", "I like flexyt's look."),
            (&["croissant"], "Crochetant is fine. I would like a crochetant please.", "Croissant is fine. I would like a croissant please."),
            (&["Kubectl", "ChargeBee", "PostgreSQL"], "Kubctl, Chargebee and PostgresQL", "Kubectl, ChargeBee and PostgreSQL"),
            (&["Raaga", "Groww"], "Ask Raga, I invest with Grow.", "Ask Raaga, I invest with Groww."),
            (&["Harshvardhan", "Indiranagar"], "He met Harshwardhan in Induranagar.", "He met Harshvardhan in Indiranagar."),
            (&["hare krishna"], "They sang Harikrishna. Then Hari Krishna.", "They sang Hare Krishna. Then Hare Krishna."),
            (&["Zerodha", "PostHog"], "On zero DHA, and Post Hog.", "On Zerodha, and PostHog."),
            (&["the vendor.com"], "See thewender.com or the wender.com today", "See the vendor.com or the vendor.com today"),
            (&["thevendor.com"], "please visit thewender.com", "please visit thevendor.com"),
            (&["José", "Zoë"], "Jose called. Then Zoe did.", "José called. Then Zoë did."),
            (&["Marks and Spencer", "AT&T"], "At Marks & Spencer, by AT and T.", "At Marks and Spencer, by AT&T."),
            (&["email"], "Send an e-mail.", "Send an email."),
            (&["Dr.", "Inc.", "O'Brien"], "Ask dr. Miller and O'Brian of Acme inc. today.", "Ask Dr. Miller and O'Brien of Acme Inc. today."),
            (&["McDonald's", "Wendy's"], "At Mcdonald's, Wendys and mcdonnald's place.", "At McDonald's, Wendy's and mcdonnald's place."),
        ]);
    }

    /// Each of these was changed until 0.4.0.
    #[test]
    fn everything_else_stays_as_it_was_said() {
        let taught: &[&str] = &[
            "Yash", "Notion", "FastAPI", "lattes", "Claude", "Terraform", "SaaS", "Vite", "Arun", "Anna", "Meera", "Kai", "LoRA", "Gemini", "GraphQL", "ChargeBee",
            ".NET", "résumé", "Donta", "Windows 11", "iPhone 16", "RTX 4060", "GPT4", "Node.js", "llama.cpp", "Ollama", "glow.co", "The One", "Hugging Face", "LinkedIn", "C++", "IT", "ivy", "Rohan",
        ];
        for said in [
            "I paid in cash later, that option was faster and therefore cheaper.",
            "He says the cause was a cloud on the site, no matter the motion or the charge.",
            "Extra lettuce, two iced lattice, a graphic, a letter and the latest plates.",
            "Varun and Tarun met Arjun, Anne, Anya and Kaya. Lola is gaming on Google Cloud.",
            "Haan, mera dost kal ghar aa raha hai.",
            "It has Windows 10, an iPhone 15, an RTX 4070 and GPT5.",
            "Open code.js, main.cpp and llama.cpp, then glow.com.",
            "Write to varun@gmail.com, rohaan@gmail.com or https://yash.example.com/Rohaan.",
            "It is what it is, and I did it. They linked in the doc, hugging faces.",
            "Bathe ones like that. The, one. I've got plan C.",
            "Don't resume, they'll net the rest.",
        ] {
            assert_eq!(with(taught, said), said);
        }
    }

    #[test]
    fn capitals_follow_the_taught_word_or_the_sentence() {
        check(&[
            (&["hare krishna", "ivy"], "Hare Krishna is a mantra. I love Ivy, and ivy too.", "Hare Krishna is a mantra. I love Ivy, and ivy too."),
            (&["New York"], "flying to new york then back from new york tomorrow", "flying to New York then back from New York tomorrow"),
            (&["Yash", "Perplexity"], "That was yash's idea, ask perplexity.", "That was Yash's idea, ask Perplexity."),
            (&["PostgreSQL", "IVY"], "connect ivy to postgresql", "connect IVY to PostgreSQL"),
            // So common that only the speech model knows which one was meant.
            (&["Will", "IT"], "Will will ask IT about it.", "Will will ask IT about it."),
        ]);
    }

    #[test]
    fn odd_letters_and_empty_words_do_no_harm() {
        check(&[(&["new york"], "İstanbul — we are flying to New York tomorrow", "İstanbul — we are flying to New York tomorrow"), (&["", " ", "...", "@raj"], "Hello... @raj", "Hello... @raj")]);
        assert_eq!(with(&["Yash"], "Ask\u{a0}yash, or\u{3000}yash@x.com"), "Ask\u{a0}Yash, or\u{3000}yash@x.com");
        assert_eq!(with(&["Yash"], ""), "");
        assert_eq!(with(&[], "cash"), "cash");
    }

    #[test]
    fn sounds() {
        for (a, b) in [("vendor", "wender"), ("flexyt", "flexit"), ("raaga", "raga"), ("sara", "sarah"), ("kubectl", "kubctl")] {
            assert_eq!(sound(a), sound(b), "{a} {b}");
        }
        for (a, b) in [("lettuce", "lattes"), ("anna", "anne"), ("anya", "anna"), ("claude", "cloud"), ("aditi", "aditya"), ("cash", "yash")] {
            assert_ne!(sound(a), sound(b), "{a} {b}");
        }
    }

    /// The longest dictionary that Settings lets in, and five minutes of talk with many names.
    #[test]
    fn a_long_dictionary_holds_nobody_up() {
        const S: [&str; 18] = ["kal", "vor", "mire", "tosh", "ben", "gal", "uru", "shen", "pri", "ya", "lon", "dre", "wick", "fa", "zim", "oke", "ster", "nim"];
        let word = |i: usize| format!("{}{}{}", S[i % 18], S[i / 18 % 18], S[i / 324 % 18]);
        let words: Vec<String> = (0..5000).map(word).collect();
        let phrases: Vec<String> = (0..5000).map(|i| format!("{} {}", word(i), word(i + 7))).collect();
        let text: String = (0..60).map(|i| format!("Yesterday our printing company sent {}o seventeen boxes, although Marianne ordered twenty. ", word(i * 83))).collect();
        for dictionary in [words, phrases] {
            let t = std::time::Instant::now();
            apply_dictionary(&text, &dictionary);
            println!("{} words against 5,000 in {} ms", text.split_whitespace().count(), t.elapsed().as_millis());
            assert!(t.elapsed().as_secs() < 1 || cfg!(debug_assertions));
        }
    }

    #[test]
    fn snippets_replace_the_trigger_anywhere_as_whole_words() {
        let saved = |list: &[(&str, &str)]| list.iter().map(|(a, b)| Snippet { trigger: a.to_string(), text: b.to_string() }).collect::<Vec<_>>();
        let s = saved(&[
            ("my email", "yash@example.com"),
            ("My email address", "work@example.com"),
            ("my wifi password", "Blue-Fox 7"),
            ("address two", "2 Hill Road\nPune"),
            ("what's my link", "https://example.com/a_b"),
            ("sign off", "Best,\nYash"),
        ]);
        for (said, wanted) in [
            // The whole dictation is the trigger: exactly the saved text, no full stop.
            ("My email.", "yash@example.com"),
            ("  my EMAIL ", "yash@example.com"),
            ("Address 2.", "2 Hill Road\nPune"),
            // Inside a sentence, the punctuation around it is kept.
            ("Can you send that to my email?", "Can you send that to yash@example.com?"),
            ("My email, please.", "yash@example.com, please."),
            ("Héllo my email, ok", "Héllo yash@example.com, ok"),
            ("Use my email address here.", "Use work@example.com here."),
            // As the speech model and the rule books write it.
            ("Use my e-mail or my Wi-Fi password.", "Use yash@example.com or Blue-Fox 7."),
            ("See what\u{2019}s my link, then address two and sign-off.", "See https://example.com/a_b, then 2 Hill Road\nPune and Best,\nYash."),
            ("My email my email", "yash@example.com yash@example.com"),
            // Whole words only; everything else is untouched.
            ("Check my emails.", "Check my emails."),
            ("My email's full, enemy email.", "My email's full, enemy email."),
            ("", ""),
        ] {
            assert_eq!(apply_snippets(said, &s), wanted, "{said:?}");
        }
        assert_eq!(apply_snippets("Nothing saved.", &[]), "Nothing saved.");
        assert_eq!(apply_snippets("...", &saved(&[("...", "x")])), "...");
    }

    #[test]
    fn saved_texts_survive_grammar_and_formal() {
        let s: Vec<Snippet> = [("a", "Best regards,\nSam"), ("b", "Your refund is on its way."), ("c", "sam@example.com"), ("d", "1"), ("e", "Sam")]
            .map(|(a, b)| Snippet { trigger: a.into(), text: b.into() })
            .into();
        let text = "Hi Sam, Samuel wrote. Your refund is on its way. Mail 1 to sam@example.com, sam@example.com. Best regards,\nSam";
        let (plain, hidden) = hide_snippets(text, &s);
        assert!(!plain.contains("refund") && !plain.contains('@') && !plain.contains('\n') && plain.contains("Samuel"), "{plain}");
        assert_eq!(show_snippets(&plain, &hidden), text);
        // What the model makes of the end of a saved sentence doesn't count.
        let (plain, hidden) = hide_snippets("Hello. Your refund is on its way. let me know", &s);
        assert_eq!(plain, "Hello. snippet_1. let me know");
        assert_eq!(show_snippets("Hello. Snippet_1, please let me know.", &hidden), "Hello. Your refund is on its way. please let me know.");
        assert_eq!(hide_snippets("Nothing saved.", &[]), ("Nothing saved.".to_string(), vec![]));
        assert_eq!(show_snippets("SNIPPET_1 and \u{df}snippet_1", &["see snippet_1"]), "see snippet_1 and \u{df}see snippet_1");
        let many: Vec<Snippet> = (0..12).map(|i| Snippet { trigger: i.to_string(), text: format!("text{}", "x".repeat(20 - i)) }).collect();
        let text = many.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
        let (plain, hidden) = hide_snippets(&text, &many);
        assert_eq!((hidden.len(), show_snippets(&plain, &hidden)), (12, text));
    }
}
