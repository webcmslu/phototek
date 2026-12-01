//! Reads what the user wrote to describe a memory ("Metz with Marie, summer
//! 2023, with a sentimental song") and finds what it names: places, people,
//! dates, things the photos show, event folders and the music's mood. Words
//! it doesn't know ("my", "experiences", "outings") are left aside.
//!
//! It works with no language model: the places and people come from the
//! library itself, the dates, moods and things from word lists in English,
//! French and German (the things from search by content, see clip.rs).
//! `collections::describe` turns the result into a memory.

use crate::clip::{concepts_for, fold};

/// The music a memory plays (see memories.ts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    /// Slow chords: sentimental, calm, nostalgic.
    Gentle,
    /// A light arpeggio: happy, festive, energetic.
    Bright,
}

impl Mood {
    /// The music style memories.ts plays for it.
    pub fn style(self) -> &'static str {
        match self {
            Mood::Gentle => "pads",
            Mood::Bright => "light",
        }
    }
}

/// What one part of the description was taken for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Sense {
    Place,
    Person,
    Date,
    Thing,
    Event,
    Mood,
}

/// What the description names, ready to select photos with.
#[derive(Debug, Default)]
pub struct Description {
    /// Indices into the places given to `read`.
    pub places: Vec<usize>,
    /// Indices into the people given to `read`.
    pub people: Vec<usize>,
    pub years: Vec<i32>,
    /// 1 to 12.
    pub months: Vec<u32>,
    /// Holidays: from (month, day) to (month, day), the end included.
    pub holidays: Vec<((u32, u32), (u32, u32))>,
    /// Concept keys (see clip.rs).
    pub things: Vec<&'static str>,
    /// Folded words to find in folder names.
    pub events: Vec<String>,
    pub mood: Option<Mood>,
    /// Each understood part, as written, and what it was taken for.
    pub understood: Vec<(String, Sense)>,
}

impl Description {
    /// Nothing to select photos with (a mood alone selects nothing).
    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
            && self.people.is_empty()
            && self.years.is_empty()
            && self.months.is_empty()
            && self.holidays.is_empty()
            && self.things.is_empty()
            && self.events.is_empty()
    }
}

const GENTLE: &[&str] = &[
    "sentimental",
    "sentimentale",
    "emotional",
    "emotionale",
    "emotionnel",
    "emotionnelle",
    "emouvant",
    "emouvante",
    "emotive",
    "nostalgic",
    "nostalgique",
    "nostalgisch",
    "sad",
    "triste",
    "traurig",
    "calm",
    "calme",
    "ruhig",
    "peaceful",
    "paisible",
    "doux",
    "douce",
    "soft",
    "gentle",
    "sanft",
    "romantic",
    "romantique",
    "romantisch",
    "melancholic",
    "melancolique",
    "melancholisch",
    "slow",
    "lent",
    "lente",
    "langsam",
    "relaxing",
    "relaxant",
    "relaxante",
    "zen",
    "tender",
    "tendre",
    "zartlich",
    "gefuhlvoll",
    "gefuhlvollen",
    "sanften",
    "ruhigen",
    "quiet",
    "dreamy",
    "reveur",
    "reveuse",
    "vertraumt",
];

const BRIGHT: &[&str] = &[
    "happy",
    "joyful",
    "joyeux",
    "joyeuse",
    "gai",
    "gaie",
    "fun",
    "funny",
    "drole",
    "lustig",
    "frohlich",
    "upbeat",
    "energetic",
    "energique",
    "dynamic",
    "dynamique",
    "dynamisch",
    "festive",
    "festif",
    "cheerful",
    "playful",
    "enjoue",
    "enjouee",
    "fast",
    "rapide",
    "schnell",
    "entrainant",
    "entrainante",
    "heiter",
    "beschwingt",
    "lively",
    "vivant",
    "vivante",
    "lebhaft",
    "bright",
    "uplifting",
    "joyous",
    "froh",
];

/// Month names, and the short forms people write.
const MONTHS: &[(&str, u32)] = &[
    ("january", 1),
    ("janvier", 1),
    ("januar", 1),
    ("jan", 1),
    ("february", 2),
    ("fevrier", 2),
    ("februar", 2),
    ("feb", 2),
    ("march", 3),
    ("mars", 3),
    ("marz", 3),
    ("maerz", 3),
    ("mar", 3),
    ("april", 4),
    ("avril", 4),
    ("apr", 4),
    ("may", 5),
    ("mai", 5),
    ("june", 6),
    ("juin", 6),
    ("juni", 6),
    ("jun", 6),
    ("july", 7),
    ("juillet", 7),
    ("juli", 7),
    ("jul", 7),
    ("august", 8),
    ("aout", 8),
    ("aug", 8),
    ("september", 9),
    ("septembre", 9),
    ("sep", 9),
    ("sept", 9),
    ("october", 10),
    ("octobre", 10),
    ("oktober", 10),
    ("oct", 10),
    ("okt", 10),
    ("november", 11),
    ("novembre", 11),
    ("nov", 11),
    ("december", 12),
    ("decembre", 12),
    ("dezember", 12),
    ("dec", 12),
    ("dez", 12),
];

const SEASONS: &[(&str, [u32; 3])] = &[
    ("summer", [6, 7, 8]),
    ("summers", [6, 7, 8]),
    ("ete", [6, 7, 8]),
    ("sommer", [6, 7, 8]),
    ("estival", [6, 7, 8]),
    ("estivale", [6, 7, 8]),
    ("winter", [12, 1, 2]),
    ("winters", [12, 1, 2]),
    ("hiver", [12, 1, 2]),
    ("hivernal", [12, 1, 2]),
    ("spring", [3, 4, 5]),
    ("printemps", [3, 4, 5]),
    ("fruhling", [3, 4, 5]),
    ("fruehling", [3, 4, 5]),
    ("fruhjahr", [3, 4, 5]),
    ("autumn", [9, 10, 11]),
    ("fall", [9, 10, 11]),
    ("automne", [9, 10, 11]),
    ("herbst", [9, 10, 11]),
];

/// A (month, day) in the year.
type MonthDay = (u32, u32);

/// Holidays photographed every year, as dates: they need no search by content.
const HOLIDAYS: &[(&str, MonthDay, MonthDay)] = &[
    ("christmas", (12, 20), (12, 27)),
    ("xmas", (12, 20), (12, 27)),
    ("noel", (12, 20), (12, 27)),
    ("weihnachten", (12, 20), (12, 27)),
    ("reveillon", (12, 31), (12, 31)),
    ("silvester", (12, 31), (12, 31)),
    ("halloween", (10, 31), (10, 31)),
];

/// Words that say nothing about which photos (they never name an event folder).
const FILLER: &[&str] = &[
    // English
    "a",
    "an",
    "the",
    "my",
    "our",
    "your",
    "his",
    "her",
    "their",
    "of",
    "in",
    "at",
    "on",
    "with",
    "and",
    "or",
    "to",
    "from",
    "for",
    "by",
    "during",
    "all",
    "some",
    "best",
    "most",
    "memories",
    "memory",
    "moments",
    "moment",
    "experiences",
    "experience",
    "outings",
    "outing",
    "times",
    "time",
    "days",
    "day",
    "photos",
    "photo",
    "pictures",
    "picture",
    "song",
    "songs",
    "music",
    "tune",
    "movie",
    "film",
    "video",
    "over",
    "years",
    "year",
    "highlights",
    "life",
    "story",
    "us",
    "me",
    "we",
    "together",
    "trip",
    "trips",
    // French
    "le",
    "la",
    "les",
    "un",
    "une",
    "des",
    "du",
    "de",
    "d",
    "l",
    "mon",
    "ma",
    "mes",
    "notre",
    "nos",
    "ton",
    "ta",
    "tes",
    "son",
    "sa",
    "ses",
    "leur",
    "leurs",
    "en",
    "au",
    "aux",
    "avec",
    "et",
    "ou",
    "pour",
    "par",
    "pendant",
    "sur",
    "dans",
    "chez",
    "tous",
    "toutes",
    "tout",
    "meilleurs",
    "meilleures",
    "souvenirs",
    "souvenir",
    "moments",
    "sorties",
    "sortie",
    "experiences",
    "jours",
    "jour",
    "chanson",
    "musique",
    "fil",
    "annees",
    "annee",
    "ans",
    "nous",
    "ensemble",
    "voyage",
    "voyages",
    "vie",
    "histoire",
    // German
    "der",
    "die",
    "das",
    "ein",
    "eine",
    "einen",
    "mein",
    "meine",
    "meinen",
    "unser",
    "unsere",
    "mit",
    "und",
    "oder",
    "im",
    "am",
    "um",
    "von",
    "vom",
    "zum",
    "zur",
    "fur",
    "bei",
    "beim",
    "alle",
    "besten",
    "erinnerungen",
    "erinnerung",
    "momente",
    "ausfluge",
    "ausflug",
    "erlebnisse",
    "tage",
    "tag",
    "lied",
    "musik",
    "jahre",
    "jahr",
    "uns",
    "zusammen",
    "reise",
    "reisen",
    "leben",
    "geschichte",
    "einem",
    "einer",
    "lauf",
    "uber",
];

/// "last year", "l'année dernière", "letztes Jahr"…: how many years back.
fn relative_year(words: &[String]) -> Option<(usize, i32)> {
    let pair = |a: &str, b: &str| words.len() >= 2 && words[0] == a && words[1] == b;
    for (a, b, back) in [
        ("last", "year", 1),
        ("this", "year", 0),
        ("annee", "derniere", 1),
        ("cette", "annee", 0),
        ("letztes", "jahr", 1),
        ("letzten", "jahr", 1),
        ("dieses", "jahr", 0),
        ("diesem", "jahr", 0),
    ] {
        if pair(a, b) {
            return Some((2, back));
        }
    }
    None
}

/// The folded words of a text: lower case, no accents, and anything but
/// letters and digits splits ("Maizières-lès-Metz" is three words).
pub fn words(text: &str) -> Vec<String> {
    fold(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Reads `text`. `places` are the library's towns and countries, `people`
/// its named people, `folders` its folders' names (each as written);
/// `this_year` resolves "last year".
pub fn read(
    text: &str,
    places: &[String],
    people: &[String],
    folders: &[String],
    this_year: i32,
) -> Description {
    let all = words(text);
    let place_words: Vec<Vec<String>> = places.iter().map(|p| words(p)).collect();
    let people_words: Vec<Vec<String>> = people.iter().map(|p| words(p)).collect();
    let folder_words: Vec<Vec<String>> = folders.iter().map(|f| words(f)).collect();
    // The place or person whose words start at `i`, the longest first.
    let longest = |names: &[Vec<String>], i: usize| -> Option<(usize, usize)> {
        names
            .iter()
            .enumerate()
            .filter(|(_, name)| !name.is_empty() && all[i..].starts_with(name))
            .max_by_key(|(_, name)| name.len())
            .map(|(index, name)| (index, name.len()))
    };

    let mut out = Description::default();
    let mut i = 0;
    while i < all.len() {
        let word = all[i].as_str();
        let rest = &all[i..];
        let mut took = 1;
        if let Some((back, length)) = relative_year(rest).map(|(n, back)| (back, n)) {
            push(&mut out.years, this_year - back);
            out.understood.push((rest[..length].join(" "), Sense::Date));
            took = length;
        } else if let Some((place, length)) =
            longest(&place_words, i).filter(|(_, length)| *length > 1 || !FILLER.contains(&word))
        {
            push(&mut out.places, place);
            out.understood.push((places[place].clone(), Sense::Place));
            took = length;
        } else if let Some((person, length)) = longest(&people_words, i) {
            push(&mut out.people, person);
            out.understood.push((people[person].clone(), Sense::Person));
            took = length;
        } else if let Some(person) = first_name(&people_words, word) {
            push(&mut out.people, person);
            out.understood.push((people[person].clone(), Sense::Person));
        } else if let Some(year) = word
            .parse::<i32>()
            .ok()
            .filter(|y| word.len() == 4 && (1900..=2100).contains(y))
        {
            push(&mut out.years, year);
            out.understood.push((word.to_owned(), Sense::Date));
        } else if let Some(&(_, month)) = MONTHS.iter().find(|(name, _)| *name == word) {
            push(&mut out.months, month);
            out.understood.push((word.to_owned(), Sense::Date));
        } else if let Some((_, months)) = SEASONS.iter().find(|(name, _)| *name == word) {
            for month in months {
                push(&mut out.months, *month);
            }
            out.understood.push((word.to_owned(), Sense::Date));
        } else if let Some(&(_, from, to)) = HOLIDAYS.iter().find(|(name, _, _)| *name == word) {
            push(&mut out.holidays, (from, to));
            out.understood.push((word.to_owned(), Sense::Date));
        } else if GENTLE.contains(&word) {
            out.mood = Some(Mood::Gentle);
            out.understood.push((word.to_owned(), Sense::Mood));
        } else if BRIGHT.contains(&word) {
            out.mood = Some(Mood::Bright);
            out.understood.push((word.to_owned(), Sense::Mood));
        } else if FILLER.contains(&word) {
            // Says nothing about the photos.
        } else if let Some((concepts, length)) = thing(rest) {
            for concept in concepts {
                push(&mut out.things, concept);
            }
            out.understood
                .push((rest[..length].join(" "), Sense::Thing));
            took = length;
        } else if word.chars().count() >= 4
            && folder_words
                .iter()
                .any(|folder| folder.iter().any(|w| w == word))
        {
            push(&mut out.events, word.to_owned());
            out.understood.push((word.to_owned(), Sense::Event));
        }
        i += took;
    }
    out
}

/// A person called by their first name alone, if only one has it.
fn first_name(people: &[Vec<String>], word: &str) -> Option<usize> {
    if word.chars().count() < 3 || FILLER.contains(&word) {
        return None;
    }
    let mut found = people
        .iter()
        .enumerate()
        .filter(|(_, name)| name.first().is_some_and(|first| first == word));
    let (index, _) = found.next()?;
    found.next().is_none().then_some(index)
}

/// What the photos show, named by the words at the start of `words` (up to
/// three, as in "feu d artifice"), and how many words it took.
fn thing(words: &[String]) -> Option<(Vec<&'static str>, usize)> {
    for length in (1..=words.len().min(3)).rev() {
        let phrase = words[..length].join(" ");
        let mut concepts = concepts_for(&phrase);
        if concepts.is_empty() && length > 1 {
            concepts = concepts_for(&words[..length].join("'"));
        }
        if concepts.is_empty() && length == 1 {
            // "bikes", "plages": the singular.
            if let Some(single) = phrase.strip_suffix('s').filter(|s| s.len() >= 3) {
                concepts = concepts_for(single);
            }
        }
        if !concepts.is_empty() {
            return Some((concepts, length));
        }
    }
    None
}

fn push<T: PartialEq>(list: &mut Vec<T>, value: T) {
    if !list.contains(&value) {
        list.push(value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn places_people_dates_and_mood() {
        let places = names(&["Metz", "Maizières-lès-Metz", "France", "Hauconcourt"]);
        let people = names(&["Marie Dupont", "Paul"]);
        let read = read(
            "My Maizières-lès-Metz experiences with Marie, summer 2023, with a sentimental song",
            &places,
            &people,
            &[],
            2026,
        );
        assert_eq!(read.places, vec![1]);
        assert_eq!(read.people, vec![0]);
        assert_eq!(read.years, vec![2023]);
        assert_eq!(read.months, vec![6, 7, 8]);
        assert_eq!(read.mood, Some(Mood::Gentle));
    }

    #[test]
    fn french_and_relative_years() {
        let read = read(
            "Les sorties à Hauconcourt l'année dernière, en juillet, joyeux",
            &names(&["Hauconcourt"]),
            &[],
            &[],
            2026,
        );
        assert_eq!(read.places, vec![0]);
        assert_eq!(read.years, vec![2025]);
        assert_eq!(read.months, vec![7]);
        assert_eq!(read.mood, Some(Mood::Bright));
        let christmas = super::read("Noël 2022", &[], &[], &[], 2026);
        assert_eq!(christmas.holidays, vec![((12, 20), (12, 27))]);
        assert!(christmas.things.is_empty());
    }

    #[test]
    fn event_folders_and_unknown_words() {
        let read = read(
            "Sardaigne experiences",
            &[],
            &[],
            &names(&["2013-08 Sardaigne"]),
            2026,
        );
        assert_eq!(read.events, vec!["sardaigne".to_owned()]);
        let nothing = read_nothing();
        assert!(nothing.is_empty());
    }

    fn read_nothing() -> Description {
        read("my wonderful experiences", &[], &[], &[], 2026)
    }

    /// The ideas DescribeMemory.svelte offers, in each language, read back.
    #[test]
    fn the_suggested_ideas_are_understood() {
        let places = names(&["Metz", "Talange"]);
        let people = names(&["Théo"]);
        for text in ["Moments in Metz", "Moments à Metz", "Momente in Metz"] {
            let read = read(text, &places, &people, &[], 2026);
            assert_eq!(read.places, vec![0], "{text}");
            assert_eq!(read.understood.len(), 1, "{text}");
        }
        for text in [
            "Théo over the years",
            "Théo au fil des années",
            "Théo im Lauf der Jahre",
        ] {
            let read = read(text, &places, &people, &[], 2026);
            assert_eq!(read.people, vec![0], "{text}");
            assert_eq!(read.understood.len(), 1, "{text}");
        }
        for text in [
            "Talange in 2019, with a gentle song",
            "Talange en 2019, avec une chanson douce",
            "Talange 2019, mit einem sanften Lied",
        ] {
            let read = read(text, &places, &people, &[], 2026);
            assert_eq!(read.places, vec![1], "{text}");
            assert_eq!(read.years, vec![2019], "{text}");
            assert_eq!(read.mood, Some(Mood::Gentle), "{text}");
            assert_eq!(read.understood.len(), 3, "{text}");
        }
    }

    #[test]
    fn a_first_name_shared_by_two_is_not_guessed() {
        let people = names(&["Marie Dupont", "Marie Curie"]);
        assert!(read("with Marie", &[], &people, &[], 2026)
            .people
            .is_empty());
        assert_eq!(
            read("with Marie Curie", &[], &people, &[], 2026).people,
            vec![1]
        );
    }
}
