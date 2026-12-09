//! Ponte com o back: `window.__TAURI__.core.invoke` (o Tauri expõe com `withGlobalTauri`).
//!
//! Fora do app (navegador comum, `trunk serve`, testes de tela) não há `__TAURI__`: o Painel e a EFAPE
//! são montados aqui mesmo com o exemplo SINTÉTICO (o domínio `ordoc-core` compila em WASM); Pedidos
//! vem sem réplica e a IA pede para abrir o app.

use ordoc_core::visao::{
    montar_painel, visao_painel, EntradaPainel, EncontroVisao, SemanaVisao, VisaoEfape, VisaoPedido,
    VisaoPedidos,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke, catch)]
    async fn invoke_tauri(cmd: &str, args: JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], js_name = listen, catch)]
    async fn listen_tauri(evento: &str, cb: &Closure<dyn FnMut(JsValue)>) -> Result<JsValue, JsValue>;
}

/// Ouve um evento do back (`app.emit`) pela vida inteira do app; `cb` recebe o `payload` em JSON.
pub fn ouvir(evento: &'static str, cb: impl Fn(serde_json::Value) + 'static) {
    if !tem_tauri() {
        return;
    }
    let f = Closure::<dyn FnMut(JsValue)>::new(move |ev: JsValue| {
        let payload = js_sys::Reflect::get(&ev, &JsValue::from_str("payload")).unwrap_or(JsValue::NULL);
        if let Ok(v) = serde_wasm_bindgen::from_value::<serde_json::Value>(payload) {
            cb(v);
        }
    });
    wasm_bindgen_futures::spawn_local(async move {
        let _ = listen_tauri(evento, &f).await;
        f.forget();
    });
}

pub const SO_NO_APP: &str = "Isto só funciona dentro do app Ordoc (aqui é a prévia no navegador).";
const FONTE_PREVIA: &str = "prévia no navegador com o exemplo sintético";

const EXEMPLO_PAINEL: &str = include_str!("../exemplos/painel.json");
const EXEMPLO_PEDIDOS: &str = include_str!("../exemplos/pedidos.json");
const EXEMPLO_EFAPE: &str = include_str!("../exemplos/efape.json");
const EXEMPLO_OPORTUNIDADES: &str = include_str!("../exemplos/oportunidades.json");

pub fn tem_tauri() -> bool {
    js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("__TAURI__"))
        .map(|v| !v.is_undefined() && !v.is_null())
        .unwrap_or(false)
}

/// Chama um comando do back. Os argumentos viram objeto JS simples (o Tauri não aceita `Map`).
pub async fn chamar<T: DeserializeOwned>(cmd: &str, args: impl Serialize) -> Result<T, String> {
    if !tem_tauri() {
        return previa(cmd);
    }
    let a = args
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(|e| e.to_string())?;
    match invoke_tauri(cmd, a).await {
        Ok(v) => serde_wasm_bindgen::from_value(v).map_err(|e| format!("resposta fora do contrato: {e}")),
        Err(e) => Err(e.as_string().unwrap_or_else(|| "o Ordoc não respondeu".into())),
    }
}

#[derive(Deserialize)]
struct PedidosExemplo {
    pedidos: Vec<PedidoExemplo>,
}

#[derive(Deserialize)]
struct PedidoExemplo {
    canal: String,
    protocolo: String,
    assunto: String,
    aberto_em: String,
    situacao: String,
    #[serde(default)]
    respondido_em: Option<String>,
    #[serde(default)]
    resposta: Option<String>,
}

#[derive(Deserialize)]
struct EfapeExemplo {
    #[serde(default)]
    semanas: Vec<SemanaVisao>,
    #[serde(default)]
    encontros: Vec<EncontroVisao>,
}

fn json<T: DeserializeOwned>(texto: &str) -> Result<T, String> {
    serde_json::from_str(texto).map_err(|e| e.to_string())
}

/// Converte para `T` passando por JSON (os tipos da prévia são os mesmos do contrato).
fn como<T: DeserializeOwned>(valor: impl Serialize) -> Result<T, String> {
    serde_json::to_value(valor)
        .and_then(serde_json::from_value)
        .map_err(|e| e.to_string())
}

fn previa<T: DeserializeOwned>(cmd: &str) -> Result<T, String> {
    match cmd {
        "painel" => {
            let e: EntradaPainel = json(EXEMPLO_PAINEL)?;
            let p = montar_painel(&e).map_err(|e| e.to_string())?;
            como(visao_painel(&p, &e.hoje, FONTE_PREVIA).map_err(|e| e.to_string())?)
        }
        "pedidos" => {
            let e: PedidosExemplo = json(EXEMPLO_PEDIDOS)?;
            como(VisaoPedidos {
                fonte: format!("{FONTE_PREVIA} (as réplicas só aparecem no app)"),
                pedidos: e
                    .pedidos
                    .into_iter()
                    .map(|p| VisaoPedido {
                        canal: p.canal,
                        protocolo: p.protocolo,
                        assunto: p.assunto,
                        aberto_em: p.aberto_em,
                        situacao: p.situacao,
                        respondido_em: p.respondido_em,
                        // prévia: réplica de exemplo (fictícia) para ver o assistente de preenchimento
                        replica: p.resposta.as_ref().map(|_| ordoc_core::visao::VisaoReplica {
                            codigo: "R1".into(),
                            rotulo: "Exemplo da prévia".into(),
                            orientacao: "No app, a regra escolhe a réplica pela resposta.".into(),
                            modelo: Some(
                                "Protocolo [PROTOCOLO]. A resposta de [DATA_RESPOSTA] não atende ao pedido; peço o \
                                 encaminhamento à [URE]."
                                    .into(),
                            ),
                            limites: "Prévia sem dados reais.".into(),
                        }),
                        resposta: p.resposta,
                    })
                    .collect(),
            })
        }
        "efape" => {
            let e: EfapeExemplo = json(EXEMPLO_EFAPE)?;
            como(VisaoEfape {
                fonte: FONTE_PREVIA.into(),
                semanas: e.semanas,
                encontros: e.encontros,
                links: Vec::new(),
            })
        }
        "portais" => como(serde_json::json!([
            {"id": "Sed", "nome": "SED", "perfil": "sed", "url": "https://sed.educacao.sp.gov.br/"},
            {"id": "AvaEfape", "nome": "AVA-EFAPE", "perfil": "sed", "url": "https://avaefape.educacao.sp.gov.br/my/"},
            {"id": "Outlook", "nome": "Outlook", "perfil": "microsoft", "url": "https://outlook.cloud.microsoft/mail/"},
            {"id": "TeamsWeb", "nome": "Teams (web)", "perfil": "microsoft", "url": "https://teams.microsoft.com/"},
            {"id": "OneDrive", "nome": "OneDrive da escola", "perfil": "microsoft", "url": "https://seducsp-my.sharepoint.com/shared"},
            {"id": "DiarioProfessor", "nome": "Diário de Classe (professor)", "perfil": "sed", "url": "https://saladofuturoprofessor.educacao.sp.gov.br/Inicio"}
        ])),
        "pasta_dados" => como("(no app: %APPDATA%\\com.ordoc.app\\dados)"),
        // dados FICTÍCIOS para ver a tela Diário fora do app
        "diario_aulas_do_dia" => como(serde_json::json!({
            "data": "2026-11-18", "aviso": "",
            "turmas": [["Escola Exemplo", "2ª SÉRIE A"], ["Escola Exemplo", "2ª SÉRIE C"], ["Escola Modelo", "3ª SÉRIE B"]],
            "aulas": [
                {"inicio": "07:00", "fim": "07:50", "escola": "Escola Modelo", "turma": "3ª SÉRIE B", "disciplina": "PROGRAMAÇÃO BACK-END", "cor": "branco"},
                {"inicio": "07:50", "fim": "08:40", "escola": "Escola Exemplo", "turma": "2ª SÉRIE C", "disciplina": "LÓGICA E LINGUAGEM DE PROGRAMAÇÃO", "cor": "verde"},
                {"inicio": "08:40", "fim": "09:30", "escola": "Escola Modelo", "turma": "3ª SÉRIE B", "disciplina": "MODELAGEM E DESENVOLVIMENTO DE BANCO DE DADOS", "cor": "amarelo"},
                {"inicio": "11:30", "fim": "12:20", "escola": "Escola Exemplo", "turma": "2ª SÉRIE C", "disciplina": "LÓGICA E LINGUAGEM DE PROGRAMAÇÃO", "cor": "branco"}
            ]
        })),
        "preferencias" => como(serde_json::json!({ "perfil_diario": "" })),
        "preferencias_salvar" => como(serde_json::Value::Null),
        "preenchimento_campos" => como(serde_json::json!({ "id": "modelo", "titulo": "Preencher o modelo", "campos": [
            {"chave": "PROTOCOLO", "rotulo": "Número do protocolo", "tipo": {"tipo": "protocolo"}, "ajuda": "16 dígitos"},
            {"chave": "DATA_RESPOSTA", "rotulo": "Data da resposta", "tipo": {"tipo": "data"}, "ajuda": "dd/mm/aaaa"},
            {"chave": "URE", "rotulo": "Diretoria de Ensino (URE)", "tipo": {"tipo": "texto"}, "ajuda": ""}
        ]})),
        "relatorio_escolhas" => como(serde_json::json!([
            {"escola": "Escola Exemplo", "turma": "2ª C", "alunos": ["Ana Fictícia", "Bruno Fictício"]},
            {"escola": "Escola Exemplo", "turma": "3ª B", "alunos": []}
        ])),
        "oportunidades" => {
            let mut v: serde_json::Value = json(EXEMPLO_OPORTUNIDADES)?;
            for o in v.get_mut("itens").and_then(|i| i.as_array_mut()).into_iter().flatten() {
                o["da_area"] = serde_json::Value::Bool(true);
            }
            v["fonte"] = FONTE_PREVIA.into();
            v["canais"] = serde_json::json!([]);
            v["areas"] = serde_json::json!([]);
            v["cidades"] = serde_json::json!([]);
            v["arquivo_perfil"] = "(no app)".into();
            como(v)
        }
        "pei_pastas" | "pei_pastas_salvar" => como(serde_json::json!([{ "pasta": "PEI - ESCOLA EXEMPLO", "dentro": "TÉCNICO/Professor/PEI" }])),
        // pareamento FICTÍCIO (endereço de documentação, nenhum aparelho real) para ver o cartão fora do app
        "p2p_visao" => como(serde_json::json!({ "este_aparelho": "pc", "meu_id": "0a1b2c3d", "porta": 47821,
            "enderecos": ["192.0.2.10:47821"], "pares": [{ "device_id": "f".repeat(32), "nome": "Celular do professor" }],
            "pendente": { "nome": "Celular do professor", "codigo": "042317" } })),
        // pacote FICTÍCIO para ver o cartão Pacote da aula (EP) fora do app
        "pacotes" => como(serde_json::json!([{ "componente": "redes", "codigo": "S24A3", "curso": "Curso de exemplo",
            "materiais": 2, "tem_registro": true, "perguntas": 3, "baixado_em": "2026-11-19 10:00" }])),
        // PEI FICTÍCIOS (nenhum estudante real) para ver o cartão fora do app
        "pei" => {
            use ordoc_core::pei::ler_pei;
            let lidos = vec![
                ler_pei("PEI/3B/Estudante Ficticio A.docx", Ok("Laudo: transtorno do espectro autista.")),
                ler_pei("PEI/3B/Estudante Ficticio B.docx", Ok("Laudo: deficiência intelectual.")),
                ler_pei("PEI/2A/Estudante Ficticio C.docx", Ok("Laudo: dislexia.")),
                ler_pei("PEI/3B/Estudante Ficticio D.pdf", Err("PDF: conferir à mão")),
            ];
            como(ordoc_core::pei::VisaoPei {
                atualizado: "2026-11-19".into(),
                turmas: ordoc_core::pei::resumo(&lidos),
                estudantes: lidos,
            })
        }
        // concurso FICTÍCIO para ver "Meus concursos" e o cartão de prazos fora do app
        "concursos" | "concurso_salvar" | "concurso_remover" => {
            let lista = vec![ordoc_core::concursos::ConcursoAcompanhado {
                id: "manual:Concurso Exemplo".into(),
                titulo: "Concurso Exemplo, Prefeitura Fictícia".into(),
                orgao: "Prefeitura Fictícia".into(),
                cargo: "Professor, cód. 999".into(),
                estado: ordoc_core::concursos::EstadoInscricao::Inscrito,
                inscricao_ate: Some("2026-12-10".into()),
                pagamento_ate: Some("2026-12-11".into()),
                prova_em: Some("2027-01-24".into()),
                taxa: "R$ 96,00".into(),
                ..Default::default()
            }];
            como(ordoc_core::concursos::visao(lista, &hoje()))
        }
        "ocorrencias_do_dia" => como(serde_json::json!([
            {"data": "2026-11-18", "turma": "2ª C", "hora": "11:42", "tipo": "infraestrutura", "descricao": "internet / computadores sem funcionar"}
        ])),
        _ => Err(SO_NO_APP.into()),
    }
}

/// Copia para a área de transferência (navigator.clipboard.writeText), sem esperar o resultado.
pub fn copiar(texto: &str) {
    let global = js_sys::global();
    let Ok(nav) = js_sys::Reflect::get(&global, &JsValue::from_str("navigator")) else {
        return;
    };
    let Ok(clip) = js_sys::Reflect::get(&nav, &JsValue::from_str("clipboard")) else {
        return;
    };
    if let Ok(f) = js_sys::Reflect::get(&clip, &JsValue::from_str("writeText")) {
        if let Ok(f) = f.dyn_into::<js_sys::Function>() {
            let _ = f.call1(&clip, &JsValue::from_str(texto));
        }
    }
}

/// Hoje (relógio do aparelho), AAAA-MM-DD.
pub fn hoje() -> String {
    let d = js_sys::Date::new_0();
    format!("{:04}-{:02}-{:02}", d.get_full_year(), d.get_month() + 1, d.get_date())
}

/// Tema salvo ("auto", "claro", "escuro"); qualquer falha do armazenamento = "auto".
pub fn tema_salvo() -> String {
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item("ordoc.tema").ok().flatten())
        .filter(|t| t == "claro" || t == "escuro" || t == "alto-contraste")
        .unwrap_or_else(|| "auto".into())
}

/// Tamanho do texto (redesign v2, 26/11/2026): 100, 115 ou 130 (%), guardado no aparelho.
pub fn fonte_salva() -> u32 {
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item("ordoc.fonte").ok().flatten())
        .and_then(|t| t.parse::<u32>().ok())
        .filter(|p| [100, 115, 130].contains(p))
        .unwrap_or(100)
}

/// Aplica o tamanho do texto: atributo `data-fonte` no `<html>` (o CSS aumenta tudo junto, layout incluído).
pub fn aplicar_fonte(pct: u32) {
    if let Some(w) = web_sys::window() {
        if let Some(el) = w.document().and_then(|d| d.document_element()) {
            let _ = if pct == 100 { el.remove_attribute("data-fonte") } else { el.set_attribute("data-fonte", &pct.to_string()) };
        }
        if let Some(s) = w.local_storage().ok().flatten() {
            let _ = s.set_item("ordoc.fonte", &pct.to_string());
        }
    }
}

pub fn aplicar_tema(tema: &str) {
    if let Some(w) = web_sys::window() {
        if let Some(el) = w.document().and_then(|d| d.document_element()) {
            let _ = if tema == "auto" {
                el.remove_attribute("data-tema")
            } else {
                el.set_attribute("data-tema", tema)
            };
        }
        if let Some(s) = w.local_storage().ok().flatten() {
            let _ = s.set_item("ordoc.tema", tema);
        }
    }
}

/// Preferência simples guardada no aparelho (ex.: barra da IA escondida); falha do armazenamento = None.
pub fn preferencia(chave: &str) -> Option<String> {
    web_sys::window().and_then(|w| w.local_storage().ok().flatten()).and_then(|s| s.get_item(chave).ok().flatten())
}

pub fn guardar_preferencia(chave: &str, valor: &str) {
    if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = s.set_item(chave, valor);
    }
}
