//! Stands in for Claude Code in the test on Windows, with no network. The request
//! brings the steps: "teste: clicar=Gravar; digitar=Nome=texto; tecla=enter".
use serde_json::{Value, json};
use std::io::{BufRead, Write};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "status") {
        println!("{}", json!({"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty"}));
        return;
    }
    let diary = std::env::current_exe().unwrap().with_file_name("perguntas.txt");
    let init = json!({"type": "system", "subtype": "init", "tools": [], "mcp_servers": [], "apiKeySource": "none"});
    for line in std::io::stdin().lock().lines() {
        let message: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let prompt = message["message"]["content"][0]["text"].as_str().unwrap().to_string();
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&diary).unwrap();
        writeln!(file, "{prompt}").unwrap();
        let answer = answer(&serde_json::from_str(&prompt).unwrap()).to_string();
        println!("{init}");
        println!("{}", json!({"type": "result", "subtype": "success", "is_error": false, "result": answer}));
        std::io::stdout().flush().unwrap();
    }
}

pub fn answer(prompt: &Value) -> Value {
    let task = prompt["pedido_da_pessoa"].as_str().unwrap();
    let steps: Vec<&str> = task.split_once(':').map_or("", |(_, steps)| steps).split(';').map(str::trim).collect();
    let none = Vec::new();
    let past = prompt["ja_feito"].as_array().unwrap_or(&none);
    let end = |say: String| json!({"fala": say, "acoes": [], "fim": true});
    if let Some(failure) = past.iter().filter_map(Value::as_str).find(|line| !line.starts_with("feito")) {
        return end(format!("FALHA {failure}"));
    }
    // What a sheet answered, to be seen in the log.
    if let Some(text) = prompt["texto_lido"].as_str().filter(|_| steps.last().is_some_and(|step| step.starts_with("buscar"))) {
        return end(text.lines().next().unwrap_or_default().into());
    }
    let Some(step) = steps.get(past.len()) else { return end("TERMINEI".into()) };
    let mut parts = step.splitn(3, '=');
    let (kind, first, second) = (parts.next().unwrap(), parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    let action = match kind {
        "clicar" | "digitar" | "mostrar" | "marcar" | "desmarcar" | "repetir" => {
            let found = prompt["controles"].as_array().unwrap_or(&none).iter().filter_map(Value::as_str).find(|line| {
                line.splitn(3, ' ').nth(2).is_some_and(|name| name.trim_end_matches(" (marcado)").trim_end_matches(" (desmarcado)") == first) && (kind != "digitar" || line.contains(" Edit "))
            });
            let Some(found) = found else { return end(format!("FALHA sem o controle {first}")) };
            json!({"tipo": kind, "alvo": found.split(' ').next(), "texto": second.replace("\\n", "\n")})
        }
        "anotar" | "concluir" => json!({"tipo": kind, "texto": first}),
        "buscar_planilha" | "organizar_planilha" | "pdf" | "criar_planilha" => json!({"tipo": kind, "nome": first, "texto": second}),
        "tecla" => json!({"tipo": kind, "teclas": first}),
        "rolar" => json!({"tipo": kind, "direcao": first, "quantidade": 4}),
        "abrir_site" => json!({"tipo": kind, "endereco": first}),
        _ => json!({"tipo": kind, "nome": first}),
    };
    json!({"fala": "", "acoes": [action], "fim": false})
}
