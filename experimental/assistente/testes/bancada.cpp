// Compares ways of using the models. Temporary.
#include "whisper.h"
#include "ggml-backend.h"
#include <chrono>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <iterator>
#include <string>
#include <vector>
static void quiet(ggml_log_level, const char *, void *) {}
int main(int argc, char ** argv) {
    whisper_log_set(quiet, nullptr); ggml_log_set(quiet, nullptr); ggml_backend_load_all();
    for (int m = 1; m <= 2; m++) {
        auto * c = whisper_init_from_file_with_params(argv[m], whisper_context_default_params());
        for (int variant = 0; variant < 3; variant++) {
            std::printf("== %s variante %d\n", argv[m] + std::strlen(argv[m]) - 18, variant);
            for (int f = 3; f < argc; f++) {
                std::ifstream in(argv[f], std::ios::binary);
                std::vector<char> d((std::istreambuf_iterator<char>(in)), {});
                std::vector<float> all;
                size_t start = std::string(d.data(), 200).find("data") + 8;
                for (size_t i = start; i + 1 < d.size(); i += 2) all.push_back(*(short *)(d.data() + i) / 32768.0f);
                for (float part : {0.6f, 1.0f}) {
                    std::vector<float> s(all.begin(), all.begin() + size_t(all.size() * part));
                    if (s.size() < 17600) s.resize(17600);
                    float sec = s.size() / 16000.0f;
                    auto p = whisper_full_default_params(WHISPER_SAMPLING_GREEDY);
                    p.n_threads = 3; p.language = "pt"; p.no_context = true; p.suppress_nst = true; p.temperature_inc = 0; p.greedy.best_of = 1; p.beam_search.beam_size = 3;
                    p.print_progress = p.print_realtime = p.print_timestamps = p.print_special = false;
                    p.no_timestamps = true; p.single_segment = true;
                    int margin = 220, least = 512;
                    p.audio_ctx = std::min(1500, std::max(least, int(sec * 50) + margin));
                    if (variant == 1) p.initial_prompt = "Comandos para o computador: abre o Bloco de Notas, clica em Arquivo, pesquisa no Google, escreve, salva, rola para baixo, para tudo.";
                    if (variant == 2) p.initial_prompt = "Abre o Bloco de Notas. Clique em Arquivo. Escreva a mensagem. Pesquise no Google. Salve na área de trabalho.";
                    p.max_tokens = int(sec * 7) + 10;
                    auto t = std::chrono::steady_clock::now();
                    whisper_full(c, p, s.data(), s.size());
                    double ms = std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - t).count();
                    std::string text; float sum = 0; int n = 0;
                    for (int i = 0; i < whisper_full_n_segments(c); i++) { text += whisper_full_get_segment_text(c, i); for (int k = 0; k < whisper_full_n_tokens(c, i); k++) { sum += whisper_full_get_token_p(c, i, k); n++; } }
                    std::printf("%5.0f ms p=%.2f %4.1f s |%s\n", ms, n ? sum / n : 0, sec, text.c_str());
                }
            }
            std::fflush(stdout);
        }
        whisper_free(c);
    }
}
