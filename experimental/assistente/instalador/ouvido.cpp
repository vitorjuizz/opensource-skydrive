// Keeps the voice model loaded and turns sound into Portuguese text, with no
// network and no file. Input: count of samples (4 bytes) and samples of 16 bits,
// 16 kHz, mono. Output: one line of text for each request. The newer model also takes,
// after the count 0xFFFFFFFF, a size and a text with what the person usually says.
#include "ggml-backend.h"
#include "parakeet.h"
#include "whisper.h"
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <fcntl.h>
#include <io.h>
#include <string>
#include <vector>

extern "C" PARAKEET_API void parakeet_prefer(const char * list, float start, float word, float margin);

static void quiet(ggml_log_level, const char *, void *) {}

// The newer model: Portuguese and English, in a fraction of the time.
static int fresh(const char * file, int threads) {
    parakeet_log_set(quiet, nullptr);
    auto context_params = parakeet_context_default_params();
    context_params.use_gpu = false;
    parakeet_context * context = parakeet_init_from_file_with_params(file, context_params);
    if (!context) return 3;
    std::puts("pronto");
    std::fflush(stdout);

    const std::size_t edge = 4000; // a quarter of a second of silence at each side
    std::uint32_t count = 0;
    std::vector<std::int16_t> samples;
    std::vector<float> sound;
    while (std::fread(&count, 4, 1, stdin) == 1) {
        if (count == 0xFFFFFFFFu) {
            std::uint32_t size = 0;
            if (std::fread(&size, 4, 1, stdin) != 1 || size > 1u << 20) return 4;
            std::string list(size, '\0');
            if (std::fread(list.data(), 1, size, stdin) != size) break;
            parakeet_prefer(list.c_str(), 2.0f, 1.5f, 8.0f);
            continue;
        }
        if (count > 30u * 16000u) return 4;
        samples.resize(count);
        if (std::fread(samples.data(), 2, count, stdin) != count) break;
        // A low microphone is made louder: the model was taught with voices of one height.
        int peak = 1;
        for (const auto sample : samples) peak = std::max(peak, std::abs(static_cast<int>(sample)));
        const float scale = std::min(8.0f, 16000.0f / peak) / 32768.0f;
        sound.assign(std::max<std::size_t>(count + 2 * edge, 17600), 0.0f);
        for (std::size_t i = 0; i < count; i++) sound[edge + i] = samples[i] * scale;

        auto params = parakeet_full_default_params(PARAKEET_SAMPLING_GREEDY);
        params.n_threads = threads;
        params.no_context = true;
        std::string text;
        if (parakeet_full(context, params, sound.data(), static_cast<int>(sound.size())) == 0) {
            float sum = 0.0f;
            int tokens = 0;
            for (int i = 0; i < parakeet_full_n_segments(context); i++) {
                text += parakeet_full_get_segment_text(context, i);
                for (int t = 0; t < parakeet_full_n_tokens(context, i); t++, tokens++) sum += parakeet_full_get_token_p(context, i, t);
            }
            // Words made out of noise come with little certainty.
            if (tokens > 0 && sum / tokens < 0.30f) text.clear();
        }
        std::replace_if(text.begin(), text.end(), [](char c) { return c == '\n' || c == '\r'; }, ' ');
        std::puts(text.c_str());
        std::fflush(stdout);
    }
    parakeet_free(context);
    return 0;
}

int main(int argc, char ** argv) {
    if (argc != 4) return 2;
    const int beams = std::atoi(argv[3]);
    _setmode(_fileno(stdin), _O_BINARY);
    _setmode(_fileno(stdout), _O_BINARY);
    whisper_log_set(quiet, nullptr);
    ggml_log_set(quiet, nullptr);
    ggml_backend_load_all();
    if (std::string(argv[1]).find("parakeet") != std::string::npos) return fresh(argv[1], std::clamp(std::atoi(argv[2]), 1, 16));
    auto context_params = whisper_context_default_params();
    context_params.use_gpu = false;
    whisper_context * context = whisper_init_from_file_with_params(argv[1], context_params);
    if (!context) return 3;
    std::puts("pronto");
    std::fflush(stdout);

    std::uint32_t count = 0;
    std::vector<std::int16_t> samples;
    std::vector<float> sound;
    while (std::fread(&count, 4, 1, stdin) == 1) {
        if (count > 30u * 16000u) return 4;
        samples.resize(count);
        if (std::fread(samples.data(), 2, count, stdin) != count) break;
        // The engine refuses less than one second.
        sound.assign(std::max<std::size_t>(count, 17600), 0.0f);
        for (std::size_t i = 0; i < count; i++) sound[i] = samples[i] / 32768.0f;

        auto params = whisper_full_default_params(beams > 1 ? WHISPER_SAMPLING_BEAM_SEARCH : WHISPER_SAMPLING_GREEDY);
        params.n_threads = std::clamp(std::atoi(argv[2]), 1, 16);
        params.language = "pt";
        params.no_context = true;
        params.no_timestamps = true;
        params.single_segment = true;
        params.suppress_nst = true;
        params.temperature_inc = 0.0f;
        params.greedy.best_of = 1;
        params.beam_search.beam_size = beams;
        params.print_progress = params.print_realtime = params.print_timestamps = params.print_special = false;
        // Measured with this version: less context, or no limit of words, makes it
        // repeat the same words; the hint helps short commands and spoils long ones.
        const float seconds = sound.size() / 16000.0f;
        params.audio_ctx = std::clamp(static_cast<int>(seconds * 50) + 220, 512, 1500);
        params.max_tokens = static_cast<int>(seconds * 10) + 16;
        if (seconds < 4.0f) {
            params.initial_prompt = "Abre o Bloco de Notas. Clique em Arquivo. Escreva a mensagem. Pesquise no Google. Salve na área de trabalho.";
        }
        std::string text;
        if (whisper_full(context, params, sound.data(), static_cast<int>(sound.size())) == 0) {
            for (int i = 0; i < whisper_full_n_segments(context); i++) {
                if (whisper_full_get_segment_no_speech_prob(context, i) > 0.75f) continue;
                // Words made out of noise come with little certainty.
                float sum = 0.0f;
                const int tokens = whisper_full_n_tokens(context, i);
                for (int t = 0; t < tokens; t++) sum += whisper_full_get_token_p(context, i, t);
                if (tokens > 0 && sum / tokens > 0.40f) text += whisper_full_get_segment_text(context, i);
            }
        }
        std::replace_if(text.begin(), text.end(), [](char c) { return c == '\n' || c == '\r'; }, ' ');
        std::puts(text.c_str());
        std::fflush(stdout);
    }
    whisper_free(context);
    return 0;
}
