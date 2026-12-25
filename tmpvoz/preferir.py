#!/usr/bin/env python3
"""Changes the search of words in whisper.cpp's parakeet.cpp (MIT), in the copy that is
built here: other alphabets are never written, and the commands and names of a list are
preferred when the sound leaves a doubt. Use: preferir.py <folder of whisper.cpp>"""
import pathlib
import sys

file = pathlib.Path(sys.argv[1]) / "src" / "parakeet.cpp"
text = file.read_text(encoding="utf-8")
if "parakeet_prefer" in text:
    raise SystemExit
HELP = r'''
// ---- OSSK: what the person usually says ----
#include <cstdlib>
#include <fstream>
#include <mutex>
#include <sstream>
#include <unordered_set>

struct ossk_list {
    std::unordered_set<std::string> starts; // every beginning of a whole command
    std::unordered_set<std::string> words;  // every beginning of a word
    float start = 0.0f, word = 0.0f;
    std::vector<std::string> plain;         // each piece of the vocabulary, small and with spaces
    std::vector<char> foreign;
};
static ossk_list g_ossk;

static std::string ossk_small(const std::string & text) {
    std::string out;
    for (size_t i = 0; i < text.size(); i++) {
        const unsigned char c = text[i];
        if (c == 0xE2 && i + 2 < text.size() && (unsigned char) text[i + 1] == 0x96 && (unsigned char) text[i + 2] == 0x81) {
            out += ' ';
            i += 2;
        } else if (c == 0xC3 && i + 1 < text.size() && (unsigned char) text[i + 1] >= 0x80 && (unsigned char) text[i + 1] <= 0x9E) {
            out += (char) c;
            out += (char) ((unsigned char) text[++i] + 0x20);
        } else {
            out += (c >= 'A' && c <= 'Z') ? (char) (c + 32) : (char) c;
        }
    }
    return out;
}

// One command or name in each line. A line that begins with "=" is only words.
extern "C" PARAKEET_API void parakeet_prefer(const char * list, float start, float word) {
    g_ossk.starts.clear();
    g_ossk.words.clear();
    g_ossk.start = start;
    g_ossk.word = word;
    std::istringstream lines(list);
    std::string line;
    while (std::getline(lines, line)) {
        while (!line.empty() && (line.back() == '\r' || line.back() == ' ')) line.pop_back();
        if (line.empty()) continue;
        const bool only_words = line[0] == '=';
        line = ossk_small(only_words ? line.substr(1) : line);
        if (!only_words) {
            for (size_t size = 1; size <= line.size(); size++) g_ossk.starts.insert(" " + line.substr(0, size));
        }
        std::istringstream words(line);
        std::string one;
        while (words >> one) {
            if (one.size() < 3) continue;
            for (size_t size = 1; size <= one.size(); size++) g_ossk.words.insert(one.substr(0, size));
        }
    }
}

static void ossk_prepare(const parakeet_vocab & vocab) {
    if (!g_ossk.plain.empty()) return;
    if (const char * path = std::getenv("OSSK_LISTA")) {
        std::ifstream input(path);
        std::stringstream all;
        all << input.rdbuf();
        const char * a = std::getenv("OSSK_INICIO"), * b = std::getenv("OSSK_PALAVRA");
        parakeet_prefer(all.str().c_str(), a ? (float) atof(a) : 0.0f, b ? (float) atof(b) : 0.0f);
    }
    g_ossk.plain.resize(vocab.token_blank + 1);
    g_ossk.foreign.assign(vocab.token_blank + 1, 0);
    for (int i = 0; i < vocab.token_blank; i++) {
        const auto it = vocab.id_to_token.find(i);
        if (it == vocab.id_to_token.end()) continue;
        g_ossk.plain[i] = ossk_small(it->second);
        // Letters of other alphabets begin with these bytes; the accents of Portuguese do not.
        for (const unsigned char c : g_ossk.plain[i]) {
            if (c >= 0xC4 && c != 0xE2) g_ossk.foreign[i] = 1;
        }
    }
}

static float ossk_bonus(const std::string & said, int token) {
    const std::string & piece = g_ossk.plain[token];
    if (piece.empty()) return 0.0f;
    float bonus = 0.0f;
    if (g_ossk.start > 0.0f && said.size() < 60 && g_ossk.starts.count(said + piece)) bonus += g_ossk.start;
    if (g_ossk.word > 0.0f) {
        const std::string whole = said + piece;
        const size_t space = whole.rfind(' ');
        const std::string last = space == std::string::npos ? whole : whole.substr(space + 1);
        if (last.size() > 1 && g_ossk.words.count(last)) bonus += g_ossk.word;
    }
    return bonus;
}
// ---- OSSK end ----

static bool parakeet_decode('''


def change(old, new):
    global text
    assert text.count(old) == 1, old
    text = text.replace(old, new)


change("\nstatic bool parakeet_decode(", HELP)
change("    // Start with the blank token (8192)\n", "    ossk_prepare(pctx.vocab);\n    std::string said;\n\n    // Start with the blank token (8192)\n")
change(
    """            if (pstate.logits[i] > max_logit) {
                max_logit = pstate.logits[i];
                best_token = i;
            }
        }

        // find the max index of the duration""",
    """            if (g_ossk.foreign[i]) continue;
            if (pstate.logits[i] > max_logit) {
                max_logit = pstate.logits[i];
                best_token = i;
            }
        }
        if (g_ossk.start > 0.0f || g_ossk.word > 0.0f) {
            // Only what the sound almost chose can win by being known.
            const float limit = max_logit - g_ossk.start - g_ossk.word;
            float best = max_logit + (best_token == blank_id ? 0.0f : ossk_bonus(said, best_token));
            for (int i = 0; i < blank_id; ++i) {
                if (g_ossk.foreign[i] || i == best_token || pstate.logits[i] < limit) continue;
                const float value = pstate.logits[i] + ossk_bonus(said, i);
                if (value > best) {
                    best = value;
                    max_logit = pstate.logits[i];
                    best_token = i;
                }
            }
        }

        // find the max index of the duration""",
)
change("        pstate.decoded_tokens.push_back(best_token);\n        pstate.t_sample_us", "        said += g_ossk.plain[best_token];\n        pstate.decoded_tokens.push_back(best_token);\n        pstate.t_sample_us")
file.write_text(text, encoding="utf-8")
