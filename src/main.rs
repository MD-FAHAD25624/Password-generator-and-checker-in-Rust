// Password Generator and Checker

use rand::seq::{IndexedRandom, SliceRandom};
use rand::RngExt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};

const BAR_WIDTH: usize = 40; // width of every banner / separator line
const WORDS_FILE: &str = "words.txt"; // user-added words, one per line

const UPPERCASE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const LOWERCASE: &str = "abcdefghijklmnopqrstuvwxyz";
const DIGITS: &str = "0123456789";
const SPECIAL: &str = r#"!@#$%^&*()-_=+[]{}|;:,.<>≠?€¥¢°∞≈\/©®™✓~`•√÷×§"#;
const UNAMBIGUOUS_UPPER: &str = "ABCDEFGHJKMNPQRSTUVWXYZ";
const UNAMBIGUOUS_LOWER: &str = "abcdefghjkmnpqrstuvwxyz";
const UNAMBIGUOUS_DIGITS: &str = "23456789";
const UNAMBIGUOUS_SPECIAL: &str = r#"!@#$%^&*()-_=+[]{},.<>≠?€¥¢°∞≈\/©®™✓~`•√÷×§"#; // SPECIAL without | ; :

struct CheckResult {
    score: u32,          // 0 to 10
    label: String,       // "Very Weak", "Weak", "Fair", "Strong", "Very Strong"
    tips: Vec<String>,   // list of improvement suggestions
    passed: Vec<String>, // list of criteria the password already passes
}

struct GenOptions {
    length: usize,
    use_uppercase: bool,
    use_lowercase: bool,
    use_digits: bool,
    use_special: bool,
    avoid_ambiguous: bool,
    count: usize,
}

impl Default for GenOptions {
    fn default() -> Self {
        GenOptions {
            length: 16,
            use_uppercase: true,
            use_lowercase: true,
            use_digits: true,
            use_special: true,
            avoid_ambiguous: false,
            count: 1,
        }
    }
}

// -------------------------------------------------------
// INPUT HELPERS — the ONLY places that touch stdin
// -------------------------------------------------------

// Prints the prompt and returns the trimmed line (may be empty).
// Exits cleanly on EOF (Ctrl-D / closed input) instead of looping forever.
fn read_line(prompt: &str) -> String {
    println!("{prompt}");
    let mut input = String::new();
    match io::stdin().read_line(&mut input) {
        Ok(0) | Err(_) => {
            println!("\nInput closed. Goodbye!");
            std::process::exit(0);
        }
        Ok(_) => input.trim().into(),
    }
}

// Menu choice: asks until the user enters a number from 1 to max.
fn read_option(prompt: &str, max: usize) -> usize {
    read_usize(prompt, 1, max)
}

// Asks until the user enters a number from min to max.
fn read_usize(prompt: &str, min: usize, max: usize) -> usize {
    loop {
        match read_line(&format!("{prompt} ({min} to {max}):")).parse::<usize>() {
            Ok(n) if (min..=max).contains(&n) => return n,
            _ => println!("Please enter a number between {min} and {max}."),
        }
    }
}

// Asks until the user answers yes/y or no/n.
fn read_yes_no(prompt: &str) -> bool {
    loop {
        match read_line(&format!("{prompt} (yes/no):"))
            .to_lowercase()
            .as_str()
        {
            "yes" | "y" => return true,
            "no" | "n" => return false,
            _ => println!("Please type yes or no."),
        }
    }
}

// -------------------------------------------------------
// DISPLAY HELPERS
// -------------------------------------------------------
fn bar() -> String {
    "=".repeat(BAR_WIDTH)
}

// "=== TITLE ===" padded with '=' on both sides to BAR_WIDTH.
fn title_bar(title: &str) -> String {
    format!("{:=^width$}", format!(" {title} "), width = BAR_WIDTH)
}

// "--- Title ---" heading used at the top of each sub-menu.
fn print_heading(title: &str) {
    println!("\n--- {title} ---");
}

fn print_banner(title: &str) {
    println!("\n{}\n  {}\n{}", bar(), title, bar());
}

// -------------------------------------------------------
// GENERATORS
// -------------------------------------------------------
// The character sets the options ask for, one Vec<char> per set.
fn enabled_sets(options: &GenOptions) -> Vec<Vec<char>> {
    let (upper, lower, digits, special) = if options.avoid_ambiguous {
        (UNAMBIGUOUS_UPPER, UNAMBIGUOUS_LOWER, UNAMBIGUOUS_DIGITS, UNAMBIGUOUS_SPECIAL)
    } else {
        (UPPERCASE, LOWERCASE, DIGITS, SPECIAL)
    };

    let mut sets: Vec<Vec<char>> = Vec::new();
    if options.use_uppercase {
        sets.push(upper.chars().collect());
    }
    if options.use_lowercase {
        sets.push(lower.chars().collect());
    }
    if options.use_digits {
        sets.push(digits.chars().collect());
    }
    if options.use_special {
        sets.push(special.chars().collect());
    }
    sets
}

// Method: take one character from EACH chosen set (so every set is
// guaranteed to appear), fill the rest from all sets together, then shuffle.
fn generate_password(options: &GenOptions) -> Result<String, String> {
    let sets = enabled_sets(options);
    if sets.is_empty() {
        return Err("Error: You must select at least one character set.".into());
    }

    let pool: Vec<char> = sets.iter().flatten().copied().collect();
    let mut rng = rand::rng();

    let mut pw_chars: Vec<char> = sets.iter().map(|set| *set.choose(&mut rng).unwrap()).collect();
    while pw_chars.len() < options.length {
        pw_chars.push(*pool.choose(&mut rng).unwrap());
    }
    pw_chars.shuffle(&mut rng);

    Ok(pw_chars.into_iter().collect())
}

fn generate_pin(length: usize) -> String {
    let mut rng = rand::rng();
    let digits: Vec<char> = DIGITS.chars().collect();
    let mut pin = String::new();
    pin.push(*digits[1..].choose(&mut rng).unwrap()); // first digit is never 0
    for _ in 1..length {
        pin.push(*digits.choose(&mut rng).unwrap());
    }
    pin
}

// The built-in words (all lowercase letters only), as owned Strings.
fn default_words() -> Vec<String> {
    let words = [
        "apple", "bridge", "cloud", "kite", "lemon", "mango", "ultra", "valve", "water", "frost",
        "gloom", "haven", "onyx", "anchor", "arrow", "aspen", "autumn", "badge", "bamboo", "banjo",
        "basil", "beacon", "berry", "birch", "blaze", "blossom", "breeze", "brook", "cactus", "candle",
        "canyon", "carbon", "cedar", "cherry", "cinder", "clover", "cobalt", "comet", "copper", "coral",
        "cosmos", "cotton", "crater", "crystal", "cypress", "dagger", "daisy", "dawn", "delta",
        "desert", "dolphin", "dune", "eagle", "ember", "emerald", "engine", "falcon", "feather", "fern",
        "fiddle", "fjord", "flint", "forest", "fossil", "galaxy", "garden", "garnet", "geyser",
        "ginger", "glacier", "granite", "grove", "harbor", "hazel", "heron", "hollow", "horizon",
        "iceberg", "indigo", "island", "ivory", "jade", "jasmine", "jungle", "juniper", "kayak",
        "kernel", "lagoon", "lantern", "lava", "lilac", "lotus", "lunar", "magnet", "maple", "marble",
        "meadow", "meteor", "mirror", "mist", "moss", "nebula", "nectar", "nickel", "noble", "nutmeg",
        "oasis", "ocean", "olive", "opal", "orbit", "orchid", "otter", "oxygen", "paddle", "pebble",
        "pepper", "pillar", "pine", "planet", "plum", "polar", "prairie", "prism", "pulse", "quartz",
        "quill", "rapids", "raven", "reef", "ribbon", "river", "robin", "rocket", "saffron", "sage",
        "sapphire", "shadow", "silver", "sketch", "slate", "solar", "spark", "spruce", "summit",
        "sunset", "swallow", "thistle", "thunder", "timber", "topaz", "tundra", "tulip", "velvet",
        "violet", "walnut", "whisper", "willow", "winter", "wizard", "yonder", "zephyr", "zenith",
        "anvil", "archer", "barrel", "basalt", "bishop", "bonsai", "cabin", "canal", "castle", "cavern",
        "chapel", "cipher", "clock", "compass", "cradle", "crown", "dynamo", "eclipse", "fabric",
        "ferry", "flute", "fountain", "gadget", "glimmer", "goblet", "hammer", "harvest", "helmet",
        "hermit", "hornet", "jacket", "jigsaw", "jovial", "kettle", "ladder", "locket", "lumber",
        "mantle", "marina", "mosaic", "needle", "nimbus", "orchard", "palace", "parrot", "pioneer",
        "puzzle", "quiver", "radar", "rhythm", "saddle", "sailor", "scroll", "shuttle", "signal",
        "spindle", "statue", "tavern", "temple", "tunnel", "turret", "umbrella", "vessel", "voyage",
        "wagon", "wander", "yacht", "zigzag",
    ];
    words.iter().map(|&w| w.into()).collect()
}

// Built-in words plus any saved in WORDS_FILE.
// A missing file is fine (nothing saved yet); other problems are reported.
fn load_words() -> Vec<String> {
    let mut words = default_words();

    let text = match fs::read_to_string(WORDS_FILE) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return words,
        Err(e) => {
            println!("Warning: could not load {WORDS_FILE}: {e}");
            return words;
        }
    };

    let mut skipped: Vec<&str> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let word = line.to_lowercase();
        if !word.chars().all(|c| c.is_alphabetic()) {
            skipped.push(line); // damaged line: not a single word
        } else if !words.contains(&word) {
            words.push(word);
        }
    }
    if !skipped.is_empty() {
        println!("Warning: skipped {} invalid line(s) in {}:", skipped.len(), WORDS_FILE);
        for line in skipped {
            println!("  {line}");
        }
    }
    words
}

// Appends one word to WORDS_FILE (creates the file if needed).
fn save_word(word: &str) -> io::Result<()> {
    let mut file = OpenOptions::new().create(true).append(true).open(WORDS_FILE)?;
    writeln!(file, "{word}")
}

// Deletes WORDS_FILE and drops the words you added, keeping the built-in ones.
// Added words always sit after the built-in ones, so they are the tail of the list.
fn clear_saved_words(words: &mut Vec<String>) {
    let defaults = default_words();
    let added = &words[defaults.len()..];
    if added.is_empty() {
        println!("You haven't added any words.");
        return;
    }

    println!("These words will be deleted: {}", added.join(", "));
    if !read_yes_no("Delete ALL added words? This cannot be undone.") {
        println!("Deletion cancelled.");
        return;
    }

    match fs::remove_file(WORDS_FILE) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {} // nothing on disk; still reset the list
        Err(e) => {
            println!("Failed to delete {WORDS_FILE}: {e}");
            return;
        }
    }
    *words = defaults;
    println!("Added words deleted.");
}

// Adds user-typed words to the list (letters only, no duplicates).
// Takes the list by MUTABLE reference.
fn add_words(words: &mut Vec<String>) {
    loop {
        let new = read_line("Add the new word (or 0 to finish):").to_lowercase();
        if new == "0" {
            return;
        }
        if new.is_empty() || !new.chars().all(|c| c.is_alphabetic()) {
            println!("A word must contain letters only.");
        } else if words.contains(&new) {
            println!("Given word already exists.");
        } else {
            if let Err(e) = save_word(&new) {
                println!("Warning: could not save to {WORDS_FILE}: {e}");
            }
            words.push(new);
            println!("Word added ({} words in total).", words.len());
        }
    }
}

// Builds one passphrase. Takes the list by IMMUTABLE reference.
fn generate_passphrase(words: &[String], word_count: usize) -> String {
    let mut rng = rand::rng();
    let mut parts: Vec<String> = Vec::new();

    for _ in 0..word_count {
        let word = words.choose(&mut rng).unwrap();

        // Capitalise the first letter
        let mut chars = word.chars();
        let mut part = match chars.next() {
            Some(first) => first.to_uppercase().to_string() + chars.as_str(),
            None => String::new(),
        };

        // Half of the time, add a two-digit number
        if rng.random_bool(0.5) {
            part.push_str(&rng.random_range(10..100).to_string());
        }
        parts.push(part);
    }

    parts.join("-")
}

// -------------------------------------------------------
// PASSWORD CHECKER
// -------------------------------------------------------
fn check_password(password: &str) -> CheckResult {
    // An empty password passes nothing, so stop before any criterion can award points.
    if password.is_empty() {
        return CheckResult {
            score: 0,
            label: "Very Weak".into(),
            tips: vec!["Password cannot be empty.".into()],
            passed: Vec::new(),
        };
    }

    let mut score: u32 = 0;
    let mut tips: Vec<String> = Vec::new();
    let mut passed: Vec<String> = Vec::new();

    // --- Criterion 1: Length scoring ---
    // Length is the single most important factor in password strength
    let length = password.chars().count();

    if length < 6 {
        tips.push(format!("Too short ({length} characters). Use at least 12."));
    } else if length < 8 {
        score += 1;
        tips.push(format!("Short ({length} characters). Aim for 12 or more."));
    } else if length < 12 {
        score += 2;
        tips.push(format!("Decent length ({length} characters). 12+ is better."));
    } else if length < 16 {
        score += 3;
        passed.push(format!("Good length ({length} characters)."));
    } else {
        score += 4; // extra point for very long passwords
        passed.push(format!("Excellent length ({length} characters)."));
    }

    // --- Criterion 2: Uppercase letters ---
    // .chars() iterates over every character in the string
    // .any() returns true if ANY character satisfies the condition
    if password.chars().any(|c| c.is_uppercase()) {
        score += 1;
        passed.push("Contains uppercase letters.".into());
    } else {
        tips.push("Add uppercase letters (A-Z).".into());
    }

    // --- Criterion 3: Lowercase letters ---
    if password.chars().any(|c| c.is_lowercase()) {
        score += 1;
        passed.push("Contains lowercase letters.".into());
    } else {
        tips.push("Add lowercase letters (a-z).".into());
    }

    // --- Criterion 4: Numbers ---
    if password.chars().any(|c| c.is_ascii_digit()) {
        score += 1;
        passed.push("Contains numbers (0-9).".into());
    } else {
        tips.push("Add at least one number (0-9).".into());
    }

    // --- Criterion 5: Special characters ---
    if password.chars().any(|c| !c.is_alphanumeric() && !c.is_whitespace()) {
        score += 2; // worth more — special chars greatly increase strength
        passed.push("Contains special characters.".into());
    } else {
        tips.push("Add special characters (e.g. !@#$%^&*).".into());
    }

    // --- Criterion 6: Common weak patterns ---
    // .to_lowercase() lets us check case-insensitively
    let lower = password.to_lowercase();
    let weak_patterns = [
        "password", "123456", "qwerty", "abc123", "letmein", "welcome", "admin", "login",
        "iloveyou", "monkey", "dragon", "master", "111111", "000000", "123123", "654321", "email",
        "google",
    ];

    if weak_patterns.iter().any(|&pattern| lower.contains(pattern)) {
        // Deduct 2 points (never below 0) — common patterns are dangerous even in long passwords
        score = score.saturating_sub(2);
        tips.push("Avoid common words/patterns like 'password', '1234', 'qwerty'.".into());
    } else {
        score += 1; // the 10th point: makes a perfect password score 10/10
        passed.push("No common weak patterns found.".into());
    }

    // Length is too important to let character-class points carry a short password.
    let score = match length {
        0..=5 => score.min(4), // Weak at best
        6..=7 => score.min(6), // Fair at best
        _ => score,
    };

    // --- Map the score to a human-readable strength label ---
    let label = match score {
        0..=2 => "Very Weak",
        3..=4 => "Weak",
        5..=6 => "Fair",
        7..=8 => "Strong",
        _ => "Very Strong",
    };

    CheckResult {
        score,
        label: label.into(),
        tips,
        passed,
    }
}

// The "passed" and "tips" lists, printed the same way everywhere.
fn print_details(result: &CheckResult) {
    if !result.passed.is_empty() {
        println!("\n  What your password does well:");
        for item in &result.passed {
            println!("    [PASS] {item}");
        }
    }

    if !result.tips.is_empty() {
        println!("\n  How to improve it:");
        for tip in &result.tips {
            println!("    [TIP]  {tip}");
        }
    } else {
        println!("\n  Your password meets all criteria. Excellent!");
    }
}

// Compact version for freshly generated passwords.
fn show_strength(password: &str) {
    let result = check_password(password);
    println!("  Strength : {} ({}/10)", result.label, result.score);
    print_details(&result);
}

// Full report for a password the user typed in.
fn display_result(password: &str, result: &CheckResult) {
    print_banner("PASSWORD ANALYSIS");
    println!("  Password : {password}");
    println!("  Score    : {}/10", result.score);
    println!("  Strength : {}", result.label);
    println!("{}", bar());
    print_details(result);
    println!("{}\n", bar());
}

// -------------------------------------------------------
// MENUS
// -------------------------------------------------------

// Asks every question for the custom generator and returns the answers.
// Re-asks the character sets until at least one is chosen.
fn read_gen_options() -> GenOptions {
    let length = read_usize("Password length", 4, 128);
    if length < 12 {
        println!("Note: passwords under 12 characters are easier to crack.");
    }

    let (use_uppercase, use_lowercase, use_digits, use_special) = loop {
        let u = read_yes_no("Include uppercase letters (A-Z)");
        let l = read_yes_no("Include lowercase letters (a-z)");
        let d = read_yes_no("Include digits (0-9)");
        let s = read_yes_no("Include special characters (!@#$...)");
        if u || l || d || s {
            break (u, l, d, s);
        }
        println!("You must select at least one character set. Please answer again.\n");
    };

    GenOptions {
        length,
        use_uppercase,
        use_lowercase,
        use_digits,
        use_special,
        avoid_ambiguous: read_yes_no("Avoid ambiguous characters (0/O, 1/l/I)"),
        count: read_usize("How many passwords to generate", 1, 20),
    }
}

fn custom_password_menu() {
    print_heading("Custom Password Generator");
    let options = read_gen_options();

    print_banner("GENERATED PASSWORDS");
    for i in 1..=options.count {
        match generate_password(&options) {
            Ok(password) => {
                println!("  {i}. {password}");
                if options.count == 1 {
                    show_strength(&password);
                }
            }
            Err(msg) => {
                println!("  {msg}");
                break;
            }
        }
    }
    println!("{}\n", bar());
}

fn quick_preset_menu() {
    loop {
        print_heading("Quick Presets");
        println!("1. Basic        (12 chars, letters + numbers)");
        println!("2. Standard     (16 chars, all character sets)");
        println!("3. Max security (32 chars, all sets)");
        println!("4. Easy to type (14 chars, letters only)");
        println!("5. Back to main menu");

        let options = match read_option("Choose a preset", 5) {
            1 => GenOptions {
                length: 12,
                use_special: false,
                ..GenOptions::default()
            },
            2 => GenOptions::default(),
            3 => GenOptions {
                length: 32,
                ..GenOptions::default()
            },
            4 => GenOptions {
                length: 14,
                use_digits: false,
                use_special: false,
                avoid_ambiguous: true,
                ..GenOptions::default()
            },
            _ => break,
        };

        println!("\n{}", bar());
        match generate_password(&options) {
            Ok(pw) => {
                println!("  Generated : {pw}");
                show_strength(&pw);
            }
            Err(e) => println!("  {e}"),
        }
        println!("{}\n", bar());
    }
}

fn pin_menu() {
    print_heading("PIN Generator");
    let length = read_usize("PIN length", 4, 12);
    let count = read_usize("How many PINs to generate", 1, 10);

    print_banner("GENERATED PINs");
    for i in 1..=count {
        println!("  {}. {}", i, generate_pin(length));
    }
    println!("{}\n", bar());
}

// Asks how many words / passphrases, then prints them. Only READS the list.
fn show_passphrases(words: &[String]) {
    let word_count = read_usize("Number of words", 5, 8);
    let count = read_usize("How many passphrases to generate", 1, 10);

    print_banner("GENERATED PASSPHRASES");
    for i in 1..=count {
        let phrase = generate_passphrase(words, word_count);
        println!("  {i}. {phrase}");
        if count == 1 {
            show_strength(&phrase);
        }
    }
    println!("{}\n", bar());
}

// Borrows the word list owned by main, so added words last for the whole run.
fn passphrase_menu(words: &mut Vec<String>) {
    print_heading("Passphrase Generator");
    println!("A passphrase is random words joined together.");
    println!("Easier to remember, very secure when long enough.");

    loop {
        println!("\n1. Generate passphrases");
        println!("2. Add words ({} in list)", words.len());
        println!("3. Delete my added words");
        println!("4. Back to main menu");
        match read_option("Choose", 4) {
            1 => show_passphrases(words), // immutable borrow
            2 => add_words(words), // mutable borrow
            3 => clear_saved_words(words), // mutable borrow
            _ => return,
        }
    }
}

fn check_one_password() {
    let pw = read_line("\nEnter the password to check:");
    display_result(&pw, &check_password(&pw));
}

fn show_tips() {
    print_banner("GENERAL PASSWORD TIPS");
    println!("  1. Use at least 12 characters.");
    println!("  2. Mix uppercase, lowercase, numbers,");
    println!("     and special characters.");
    println!("  3. Never use real words from a dictionary.");
    println!("  4. Avoid personal info (name, birthday).");
    println!("  5. Use a different password for every account.");
    println!("  6. Consider a passphrase: 5+ random words");
    println!("     joined together (e.g. PurpleMonkeyTable7!).");
    println!("  7. Use a password manager to store them safely.");
    println!("{}\n", bar());
}

fn compare_passwords() {
    let count = read_usize("\nHow many passwords do you want to compare", 2, 5);

    // Collect all passwords and their results
    let mut results: Vec<(String, CheckResult)> = Vec::new();
    for i in 1..=count {
        let pw = read_line(&format!("Enter password {i}:"));
        let result = check_password(&pw);
        results.push((pw, result));
    }

    print_banner("COMPARISON RESULTS");
    for (i, (pw, result)) in results.iter().enumerate() {
        println!(
            "  {}. {:20} Score: {}/10  [{}]",
            i + 1,
            pw,
            result.score,
            result.label
        );
    }

    // Strongest password (on a tie, the first one wins)
    let mut best = &results[0];
    for item in &results {
        if item.1.score > best.1.score {
            best = item;
        }
    }
    println!(
        "\n  Strongest password: \"{}\" (Score: {}/10)",
        best.0, best.1.score
    );
    println!("{}\n", bar());
}

// -------------------------------------------------------
// MAIN
// -------------------------------------------------------
fn main() {
    let mut words = load_words(); // built-in words + saved words

    println!("{}", bar());
    println!("{:^width$}", "PASSWORD GENERATOR AND CHECKER", width = BAR_WIDTH);
    println!("{}\n", bar());

    loop {
        println!("{}", title_bar("MAIN MENU"));
        println!("1. Custom password (full control)");
        println!("2. Quick presets");
        println!("3. PIN generator");
        println!("4. Passphrase generator");
        println!("5. Check Password");
        println!("6. Show general tips for creating password");
        println!("7. Compare multiple passwords");
        println!("8. Exit");
        println!("{}", bar());

        match read_option("Choose an option", 8) {
            1 => custom_password_menu(),
            2 => quick_preset_menu(),
            3 => pin_menu(),
            4 => passphrase_menu(&mut words),
            5 => check_one_password(),
            6 => show_tips(),
            7 => compare_passwords(),
            _ => {
                println!("\nStay secure. Goodbye!");
                break;
            }
        }
    }
}
