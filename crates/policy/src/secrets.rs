//! Formats of secrets and of shell commands (S-06). An extra layer: finding
//! nothing does not prove that there is nothing (DAD-06).

const PREFIXES: [&str; 14] = ["sk-", "sk_live_", "sk_test_", "ghp_", "gho_", "ghs_", "github_pat_", "glpat-", "xoxb-", "xoxp-", "akia", "asia", "aiza", "eyj"];

pub fn looks_secret(text: &str) -> bool {
    let lower = text.to_lowercase();
    if lower.contains("-----begin") || lower.contains("bearer ") {
        return true;
    }
    if lower.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '=' | ',' | ';' | '(' | ')')).any(|word| word.len() >= 16 && PREFIXES.iter().any(|prefix| word.starts_with(prefix))) {
        return true;
    }
    numbers(text).iter().any(|digits| match digits.len() {
        // A one-time code is only recognized when it is the whole text.
        6 => text.chars().filter(|c| !c.is_whitespace()).count() == 6,
        11 => valid_cpf(digits),
        13..=19 => valid_card(digits),
        _ => false,
    })
}

/// Runs of digits, joined across the separators used in cards and documents.
fn numbers(text: &str) -> Vec<Vec<u32>> {
    let mut found = Vec::new();
    let mut run: Vec<u32> = Vec::new();
    for c in text.chars() {
        if let Some(digit) = c.to_digit(10) {
            run.push(digit);
        } else if !matches!(c, ' ' | '.' | '-') && !run.is_empty() {
            found.push(std::mem::take(&mut run));
        }
    }
    if !run.is_empty() {
        found.push(run);
    }
    found
}

fn valid_card(digits: &[u32]) -> bool {
    let sum: u32 = digits.iter().rev().enumerate().map(|(i, d)| if i % 2 == 0 { *d } else { (d * 2) / 10 + (d * 2) % 10 }).sum();
    matches!(sum % 10, 0) && digits.iter().any(|d| *d != 0)
}

fn valid_cpf(digits: &[u32]) -> bool {
    let check = |n: usize| {
        let sum: u32 = digits[..n].iter().enumerate().map(|(i, d)| d * (n + 1 - i) as u32).sum();
        (sum * 10 % 11) % 10
    };
    digits.iter().any(|d| *d != digits[0]) && check(9) == digits[9] && check(10) == digits[10]
}

const COMMANDS: [&str; 30] = [
    "rm",
    "del",
    "erase",
    "rd",
    "rmdir",
    "format",
    "sudo",
    "curl",
    "wget",
    "powershell",
    "pwsh",
    "cmd",
    "bash",
    "sh",
    "reg",
    "regedit",
    "shutdown",
    "taskkill",
    "net",
    "netsh",
    "sc",
    "iex",
    "irm",
    "iwr",
    "winget",
    "choco",
    "msiexec",
    "npm",
    "pip",
    "git",
];

pub fn looks_like_shell(text: &str) -> bool {
    let lower = text.to_lowercase();
    if ["&&", "||", "$(", "`", "| ", "> /", ">>", "invoke-", "-encodedcommand"].iter().any(|mark| lower.contains(mark)) {
        return true;
    }
    let mut words = lower.split_whitespace();
    let first = words.next().unwrap_or_default();
    let first = first.strip_suffix(".exe").unwrap_or(first);
    COMMANDS.contains(&first) && words.next().is_some()
}
