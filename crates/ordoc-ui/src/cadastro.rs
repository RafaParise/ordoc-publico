//! Preencher cadastro com o Ordoc (fase 3 da IA em toda tela, 27/11/2026). O formulário fica aberto no navegador do
//! Ordoc; aqui o professor vê o que o Ordoc já sabe, responde o que falta (um campo por vez ou tudo numa frase) e toca
//! em "Preencher na página". **Enviar é sempre ele**, na própria página.

use std::collections::BTreeMap;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ponte::chamar;

#[derive(Debug, Clone, Deserialize)]
struct MeuDado {
    chave: String,
    nome: String,
    valor: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct Campo {
    chave: String,
    rotulo: String,
    tipo: Value,
    #[serde(default)]
    obrigatorio: bool,
    #[serde(default)]
    ajuda: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct Formulario {
    id: String,
    titulo: String,
    campos: Vec<Campo>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct Plano {
    formulario: Formulario,
    dado_do_campo: BTreeMap<String, String>,
    arquivos: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
struct ValorV {
    texto: String,
    confianca: f32,
    trecho: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
struct Preench {
    valores: BTreeMap<String, ValorV>,
    faltando: Vec<String>,
    duvidas: Vec<Value>,
}

#[derive(Debug, Clone, Deserialize)]
struct Visao {
    pagina: Value,
    plano: Plano,
    preenchimento: Preench,
    perguntas: Vec<String>,
    /// CPF, RG... guardados: só entram se o professor tocar em "usar o meu" (nunca sozinhos).
    #[serde(default)]
    sugestoes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
struct Resultado {
    preenchidos: u64,
    nao_achados: Vec<u64>,
    arquivos_para_voce: u64,
}

#[derive(Serialize)]
struct Nada {}

fn opcoes(c: &Campo) -> Vec<String> {
    match c.tipo.get("tipo").and_then(Value::as_str) {
        Some("sim_nao") => vec!["Sim".into(), "Não".into()],
        _ => c.tipo.get("opcoes").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default(),
    }
}

fn tipo_input(c: &Campo) -> &'static str {
    match c.tipo.get("tipo").and_then(Value::as_str) {
        Some("data") => "date",
        Some("email") => "email",
        Some("numero") => "number",
        _ => "text",
    }
}

/// Painel do assistente ao lado da página do formulário (Android): ligado pelo botão "Preencher com o Ordoc" da página.
#[derive(Clone, Copy)]
pub struct ModoLateral(pub RwSignal<bool>);

/// O painel está à vista (false = o navegador voltou ao Ordoc: o painel some, mas guarda as respostas digitadas).
#[derive(Clone, Copy)]
pub struct PainelVisivel(pub RwSignal<bool>);

#[derive(Serialize)]
struct ArgsLateral {
    sim: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct PaginaAberta {
    sistema: String,
    formulario: bool,
    #[serde(default)]
    chave: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Duvida {
    texto: String,
}

/// O painel "Univo-Ordoc" no espaço livre ao lado da página (a página encolhe; deitado: à direita, em pé: embaixo).
/// Em qualquer sistema: conversa por texto ou fala; em formulário do Google, também preenche.
#[component]
pub fn PainelLateral() -> impl IntoView {
    let modo = expect_context::<ModoLateral>();
    let visivel = use_context::<PainelVisivel>();
    let auto = use_context::<AutoLer>();
    let (pagina, set_pagina) = signal::<Option<PaginaAberta>>(None);
    // a cada toque no botão da página, confere de novo onde a pessoa está
    Effect::new(move |_| {
        let _ = auto.map(|a| a.pedido.get());
        if modo.0.get() {
            spawn_local(async move { set_pagina.set(chamar::<PaginaAberta>("pagina_aberta", Nada {}).await.ok()) });
        }
    });
    // Memo: a mesma página respondida de novo NÃO redesenha o painel (achado no A12, 27/11: a 2ª resposta remontava o
    // leitor, que nascia sem ler e perdia as respostas já digitadas)
    let pagina = Memo::new(move |_| pagina.get());
    view! {
        <Show when=move || modo.0.get()>
            <aside class="painel-lateral" aria-label="Assistente Univo-Ordoc"
                style:display=move || if visivel.is_none_or(|v| v.0.get()) { "" } else { "none" }>
                {move || match pagina.get() {
                    Some(p) if p.formulario => view! { <AssistenteCadastro sistema=p.sistema.clone()/> }.into_any(),
                    Some(p) => view! { <ChatLateral sistema=p.sistema.clone() cabeca=true/> }.into_any(),
                    None => view! { <p class="meta">"Abrindo o assistente…"</p> }.into_any(),
                }}
            </aside>
        </Show>
    }
}

/// Conversa curta ao lado da página: pergunta por texto ou fala; a IA sabe só o NOME do sistema aberto (o conteúdo da
/// página nunca vai a IA online, regra 7).
#[component]
fn ChatLateral(sistema: String, cabeca: bool) -> impl IntoView {
    let modo = use_context::<ModoLateral>();
    let (texto, set_texto) = signal(String::new());
    let conversa = RwSignal::new(Vec::<(String, String)>::new());
    let pensando = RwSignal::new(false);
    let (aviso, set_aviso) = signal(String::new());
    let sis = StoredValue::new(sistema.clone());
    let enviar = move |pergunta: String| {
        let p = pergunta.trim().to_owned();
        if p.is_empty() || pensando.get_untracked() {
            return;
        }
        #[derive(Serialize)]
        struct Args { texto: String }
        let contexto = format!("[Estou no sistema \"{}\", aberto no navegador do Ordoc] {p}", sis.get_value());
        pensando.set(true);
        set_texto.set(String::new());
        spawn_local(async move {
            let r = match chamar::<Duvida>("perguntar", Args { texto: contexto }).await {
                Ok(d) => d.texto,
                Err(e) => format!("Não consegui responder agora: {e}"),
            };
            conversa.update(|c| c.push((p, r)));
            pensando.set(false);
        });
    };
    let falar = move |_| {
        set_aviso.set("🎙️ Ouvindo… fale a sua dúvida.".into());
        spawn_local(async move {
            match chamar::<String>("ouvir_voz", Nada {}).await {
                Ok(t) if t.trim().is_empty() => set_aviso.set("Não ouvi nada. Toque em 🎙️ de novo.".into()),
                Ok(t) => {
                    set_aviso.set(String::new());
                    enviar(t);
                }
                Err(e) => set_aviso.set(e),
            }
        });
    };
    let lado = move |sim: bool| spawn_local(async move { let _ = chamar::<()>("portal_lateral", ArgsLateral { sim }).await; });
    view! {
        <section class="chat-lateral">
            {cabeca.then(|| view! {
                <div class="cabeca-lateral">
                    <strong>"🤖 Univo-Ordoc"</strong>
                    <span class="estado-ia" role="status">{move || if pensando.get() { "🤔 Pensando…" } else if conversa.get().is_empty() { "Pergunte o que precisar" } else { "✅ Respondi" }}</span>
                    <button class="botao" title="Minimizar: a página volta a ocupar a tela" on:click=move |_| lado(false)>"▾ Minimizar"</button>
                    <button class="botao" aria-label="Fechar o assistente" on:click=move |_| { lado(false); if let Some(m) = modo { m.0.set(false); } }>"✕"</button>
                </div>
            })}
            <p class="meta">{format!("Você está em: {sistema}")}</p>
            <ul class="mensagens">
                {move || conversa.get().into_iter().map(|(p, r)| view! {
                    <li class="msg-voce">{p}</li>
                    <li class="msg-ia">{r}</li>
                }).collect::<Vec<_>>()}
            </ul>
            <form class="pedir" on:submit=move |ev| { ev.prevent_default(); enviar(texto.get_untracked()); }>
                <input type="text" placeholder="Pergunte sobre esta página…" aria-label="Pergunte ao Univo-Ordoc"
                    prop:value=move || texto.get() on:input=move |ev| set_texto.set(event_target_value(&ev))/>
                <button type="button" class="botao" aria-label="Falar a pergunta" on:click=falar>"🎙️"</button>
                <button type="submit" class="botao primario" disabled=move || pensando.get()>"Perguntar"</button>
            </form>
            <p class="meta" role="status">{move || aviso.get()}</p>
        </section>
    }
}

/// Pedido de "ler o formulário" vindo do botão da página (Android: "✍️ Preencher com o Ordoc"). `pedido` sobe a
/// cada toque; o cartão lê quando `pedido > feito` e marca `feito` (uma leitura por toque).
#[derive(Clone, Copy)]
pub struct AutoLer {
    pub pedido: RwSignal<u32>,
    pub feito: RwSignal<u32>,
}

/// "Meus dados para cadastros": guardados cifrados no aparelho, usados só para preencher formulário que o
/// professor abriu e conferiu.
#[component]
pub fn MeusDadosCadastro() -> impl IntoView {
    let (dados, set_dados) = signal::<Vec<MeuDado>>(Vec::new());
    let valores = RwSignal::new(BTreeMap::<String, String>::new());
    let (aviso, set_aviso) = signal(String::new());
    let carregar = move || {
        spawn_local(async move {
            match chamar::<Vec<MeuDado>>("cadastro_meus_dados", Nada {}).await {
                Ok(v) => {
                    valores.set(v.iter().map(|d| (d.chave.clone(), d.valor.clone())).collect());
                    set_dados.set(v);
                }
                Err(e) => set_aviso.set(e),
            }
        })
    };
    view! {
        <details class="cartao meus-dados" on:toggle=move |_| if dados.get_untracked().is_empty() { carregar() }>
            <summary>"🗂️ Meus dados para cadastros"</summary>
            <p class="explica">"Ficam cifrados só neste aparelho. O Ordoc usa para preencher formulário que VOCÊ abriu; você confere tudo e você envia."</p>
            <div class="grade-dados">
                {move || dados.get().into_iter().map(|d| {
                    let chave = d.chave.clone();
                    let chave2 = d.chave.clone();
                    view! {
                        <label class="campo-dado">
                            <span>{d.nome.clone()}</span>
                            <input type=if d.chave == "data_nascimento" { "date" } else { "text" }
                                prop:value=move || valores.get().get(&chave).cloned().unwrap_or_default()
                                on:input=move |ev| { let v = event_target_value(&ev); valores.update(|m| { m.insert(chave2.clone(), v); }); }/>
                        </label>
                    }
                }).collect::<Vec<_>>()}
            </div>
            <button class="botao primario" on:click=move |_| {
                #[derive(Serialize)]
                struct Args { dados: BTreeMap<String, String> }
                let dados = valores.get_untracked();
                spawn_local(async move {
                    match chamar::<usize>("cadastro_guardar", Args { dados }).await {
                        Ok(n) => set_aviso.set(format!("Guardado ({n} dado(s)), cifrado neste aparelho.")),
                        Err(e) => set_aviso.set(e),
                    }
                });
            }>"Guardar"</button>
            <p class="meta" role="status">{move || aviso.get()}</p>
        </details>
    }
}

// ---- Assistente passo a passo (27/11/2026, pedido do Rafael: "amigável, intuitivo para quem não sabe mexer em
// tecnologia"). Uma pergunta por vez, botões grandes, fala ou toque; no fim, revisa e preenche à vista. Enviar é ele.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Passo {
    Lendo,
    Erro,
    Resumo,
    /// Posição na fila das perguntas que faltam.
    Pergunta(usize),
    Revisar,
    Feito,
}

/// Pergunta de várias respostas (caixas de marcar): o leitor põe a ajuda "pode escolher mais de uma".
fn eh_varias(c: &Campo) -> bool {
    c.ajuda.contains("mais de uma")
}

/// Sem acento e minúsculo, para casar a fala com a opção ("nao" = "Não").
fn dobrar_txt(t: &str) -> String {
    t.trim()
        .trim_end_matches(['.', '!'])
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            x => x,
        })
        .collect()
}

/// A opção que a pessoa falou: igual, começo igual ou a opção dita dentro da frase ("eu prefiro a manhã").
fn casar_opcao(ops: &[String], falado: &str) -> Option<String> {
    let f = dobrar_txt(falado);
    if f.is_empty() {
        return None;
    }
    ops.iter()
        .find(|o| dobrar_txt(o) == f)
        .or_else(|| ops.iter().find(|o| dobrar_txt(o).starts_with(&f)))
        .or_else(|| ops.iter().find(|o| { let d = dobrar_txt(o); d.len() > 2 && f.contains(&d) }))
        .cloned()
}

/// O assistente do painel ao lado do formulário: lê sozinho, conta o que já sabe, pergunta só o que falta (uma por
/// vez), mostra a revisão e preenche a página à vista. Nunca envia.
#[component]
fn AssistenteCadastro(sistema: String) -> impl IntoView {
    let modo = use_context::<ModoLateral>();
    let (visao, set_visao) = signal::<Option<Visao>>(None);
    let valores = RwSignal::new(BTreeMap::<String, String>::new());
    // campos que vieram de "Meus dados" (não pergunta de novo nem oferece guardar)
    let sabidas = RwSignal::new(Vec::<String>::new());
    let fila = RwSignal::new(Vec::<usize>::new());
    let passo = RwSignal::new(Passo::Lendo);
    let (aviso, set_aviso) = signal(String::new());
    let (erro, set_erro) = signal(String::new());
    let ocupado = RwSignal::new(false);
    let guardou = RwSignal::new(false);
    let ver_chat = RwSignal::new(false);
    let tentar = RwSignal::new(0u32);
    // leitura: no começo e a cada "Tentar de novo"; 1ª falha tenta sozinha de novo em 2 s (página carregando)
    Effect::new(move |_| {
        let n = tentar.get();
        passo.set(Passo::Lendo);
        spawn_local(async move {
            match chamar::<Visao>("formulario_ler", Nada {}).await {
                Ok(v) => {
                    let ja: BTreeMap<String, String> =
                        v.preenchimento.valores.iter().map(|(k, x)| (k.clone(), x.texto.clone())).collect();
                    let falta: Vec<usize> = v
                        .plano
                        .formulario
                        .campos
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| ja.get(&c.chave).is_none_or(|t| t.trim().is_empty()))
                        .map(|(i, _)| i)
                        .collect();
                    let _ = sabidas.try_set(ja.keys().cloned().collect());
                    let _ = valores.try_set(ja);
                    let _ = fila.try_set(falta);
                    let _ = set_visao.try_set(Some(v));
                    let _ = passo.try_set(Passo::Resumo);
                }
                Err(e) if n % 2 == 0 => {
                    let _ = set_erro.try_set(e);
                    set_timeout(move || { let _ = tentar.try_update(|t| *t += 1); }, std::time::Duration::from_secs(2));
                }
                Err(e) => {
                    let _ = set_erro.try_set(e);
                    let _ = passo.try_set(Passo::Erro);
                }
            }
        });
    });
    // cada passo começa do topo do painel (no A12 deitado a pergunta nova ficava escondida, rolada para baixo)
    Effect::new(move |_| {
        let _ = passo.get();
        if let Some(el) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.query_selector(".painel-lateral").ok().flatten()) {
            el.set_scroll_top(0);
        }
    });
    let lado = move |sim: bool| spawn_local(async move { let _ = chamar::<()>("portal_lateral", ArgsLateral { sim }).await; });
    let campo = move |i: usize| visao.with(|v| v.as_ref().and_then(|v| v.plano.formulario.campos.get(i).cloned()));
    let total = move || visao.with(|v| v.as_ref().map(|v| v.plano.formulario.campos.len()).unwrap_or(0));
    let preencher = move || {
        let Some(v) = visao.get_untracked() else { return };
        #[derive(Serialize)]
        struct Args { pagina: Value, valores: BTreeMap<String, String> }
        ocupado.set(true);
        set_aviso.set(String::new());
        let vals: BTreeMap<String, String> = valores.get_untracked().into_iter().filter(|(_, t)| !t.trim().is_empty()).collect();
        spawn_local(async move {
            match chamar::<Resultado>("formulario_preencher", Args { pagina: v.pagina.clone(), valores: vals }).await {
                Ok(r) => {
                    let mut t = format!("Preenchi {} pergunta(s) na página.", r.preenchidos);
                    if !r.nao_achados.is_empty() {
                        t.push_str(&format!(" {} eu não achei: responda direto na página.", r.nao_achados.len()));
                    }
                    if r.arquivos_para_voce > 0 {
                        t.push_str(&format!(" {} pede(m) arquivo: anexe você.", r.arquivos_para_voce));
                    }
                    let _ = set_aviso.try_set(t);
                    let _ = passo.try_set(Passo::Feito);
                }
                Err(e) => { let _ = set_aviso.try_set(e); }
            }
            let _ = ocupado.try_set(false);
        });
    };
    // respostas novas que casam com um dado guardável (nome, e-mail, escola...): oferecer guardar
    let novas_guardaveis = move || -> BTreeMap<String, String> {
        let sab = sabidas.get();
        visao.with(|v| {
            let Some(v) = v else { return BTreeMap::new() };
            let vals = valores.get();
            v.plano
                .dado_do_campo
                .iter()
                .filter(|(campo, _)| !sab.contains(campo))
                .filter_map(|(campo, dado)| vals.get(campo).filter(|t| !t.trim().is_empty()).map(|t| (dado.clone(), t.clone())))
                .collect()
        })
    };
    let guardar = move |_| {
        #[derive(Serialize)]
        struct Args { dados: BTreeMap<String, String> }
        let dados = novas_guardaveis();
        spawn_local(async move {
            match chamar::<usize>("cadastro_acrescentar", Args { dados }).await {
                Ok(_) => { let _ = guardou.try_set(true); }
                Err(e) => { let _ = set_aviso.try_set(e); }
            }
        });
    };
    let estado = move || match passo.get() {
        Passo::Lendo => "🤔 Lendo o formulário…",
        Passo::Erro => "⚠️ Não consegui ler",
        Passo::Resumo | Passo::Pergunta(_) => "💬 Esperando você",
        Passo::Revisar => if ocupado.get() { "✍️ Preenchendo…" } else { "👀 Confira" },
        Passo::Feito => "✅ Pronto",
    };
    view! {
        <section class="assistente" aria-label="Ajudante do cadastro">
            <div class="cabeca-lateral">
                <div class="titulo-lateral">
                    <strong>"🤖 Ajudante"</strong>
                    <span class="estado-ia" role="status">{estado}</span>
                </div>
                <button class="botao" aria-label="Esconder o ajudante (a página volta a ocupar a tela)"
                    on:click=move |_| lado(false)>"▾ Esconder"</button>
                <button class="botao" aria-label="Fechar o ajudante"
                    on:click=move |_| { lado(false); if let Some(m) = modo { m.0.set(false); } }>"✕"</button>
            </div>
            {move || match passo.get() {
                Passo::Lendo => view! {
                    <p class="fala-ia">"Estou lendo as perguntas deste formulário. É rapidinho…"</p>
                }.into_any(),
                Passo::Erro => view! {
                    <p class="fala-ia">"Não consegui ler as perguntas desta página."</p>
                    <p class="meta">{move || erro.get()}</p>
                    <p class="meta">"Espere a página aparecer inteira e toque em Tentar de novo."</p>
                    <button class="botao primario grande" on:click=move |_| tentar.update(|t| *t = (*t / 2 + 1) * 2)>"↻ Tentar de novo"</button>
                }.into_any(),
                Passo::Resumo => {
                    let n = total();
                    let sei = n.saturating_sub(fila.with(Vec::len));
                    let falta = fila.with(Vec::len);
                    view! {
                        <p class="fala-ia">{format!("Este formulário tem {n} pergunta(s).")}</p>
                        {(sei > 0).then(|| view! { <p class="fala-ia">{format!("✅ {sei} eu já sei, dos seus dados guardados.")}</p> })}
                        {if falta > 0 {
                            view! {
                                <p class="fala-ia">{format!("Vou perguntar as outras {falta}, uma de cada vez. Você responde tocando ou falando.")}</p>
                                <button class="botao primario grande" on:click=move |_| passo.set(Passo::Pergunta(0))>"Começar ▶"</button>
                            }.into_any()
                        } else {
                            view! {
                                <button class="botao primario grande" on:click=move |_| passo.set(Passo::Revisar)>"Ver as respostas ▶"</button>
                            }.into_any()
                        }}
                        <p class="meta">"Eu nunca envio: no fim, quem toca em Enviar é você."</p>
                    }.into_any()
                }
                Passo::Pergunta(pos) => {
                    let n_fila = fila.with(Vec::len);
                    let Some(i) = fila.with(|f| f.get(pos).copied()) else {
                        passo.set(Passo::Revisar);
                        return ().into_any();
                    };
                    let Some(c) = campo(i) else { return ().into_any() };
                    let chave = c.chave.clone();
                    let ops = opcoes(&c);
                    let varias = eh_varias(&c);
                    let sugestao = visao.with(|v| v.as_ref().and_then(|v| v.sugestoes.get(&c.chave).cloned()));
                    let proxima = move || passo.set(if pos + 1 < n_fila { Passo::Pergunta(pos + 1) } else { Passo::Revisar });
                    let (ouvindo, set_ouvindo) = signal(String::new());
                    let k_falar = chave.clone();
                    let ops_falar = ops.clone();
                    let falar = move |_| {
                        let k = k_falar.clone();
                        let ops = ops_falar.clone();
                        set_ouvindo.set("🎙️ Ouvindo… pode falar.".into());
                        spawn_local(async move {
                            match chamar::<String>("ouvir_voz", Nada {}).await {
                                Ok(t) if t.trim().is_empty() => { let _ = set_ouvindo.try_set("Não ouvi nada. Toque em 🎙️ de novo.".into()); }
                                Ok(t) if ops.is_empty() => {
                                    let _ = valores.try_update(|m| { m.insert(k, t.trim().to_owned()); });
                                    let _ = set_ouvindo.try_set(String::new());
                                }
                                Ok(t) => match casar_opcao(&ops, &t) {
                                    Some(o) => {
                                        let _ = valores.try_update(|m| { m.insert(k, o); });
                                        let _ = set_ouvindo.try_set(String::new());
                                    }
                                    None => { let _ = set_ouvindo.try_set(format!("Ouvi \"{}\", mas não achei essa opção. Toque na resposta certa.", t.trim())); }
                                },
                                Err(e) => { let _ = set_ouvindo.try_set(e); }
                            }
                        });
                    };
                    let tem_resposta = { let k = chave.clone(); move || valores.with(|m| m.get(&k).is_some_and(|t| !t.trim().is_empty())) };
                    view! {
                        <p class="meta">{format!("Pergunta {} de {}", pos + 1, n_fila)}</p>
                        <progress class="progresso" max=n_fila.to_string() value=(pos + 1).to_string()></progress>
                        <p class="pergunta-grande">{c.rotulo.clone()}
                            {c.obrigatorio.then(|| view! { <span class="obrigatoria">" (obrigatória)"</span> })}
                        </p>
                        {(!c.ajuda.is_empty()).then(|| view! { <p class="meta">{c.ajuda.clone()}</p> })}
                        {if ops.is_empty() {
                            let k1 = chave.clone();
                            let k2 = chave.clone();
                            let tipo = tipo_input(&c);
                            view! {
                                <input class="resposta-grande" type=tipo aria-label=c.rotulo.clone() placeholder="Escreva aqui ou toque em 🎙️"
                                    prop:value=move || valores.with(|m| m.get(&k1).cloned().unwrap_or_default())
                                    on:input=move |ev| { let t = event_target_value(&ev); valores.update(|m| { m.insert(k2.clone(), t); }); }
                                    on:keydown=move |ev| if ev.key() == "Enter" { proxima(); }/>
                            }.into_any()
                        } else {
                            view! {
                                <div class="opcoes-grandes" role=if varias { "group" } else { "radiogroup" }>
                                    {ops.into_iter().map(|o| {
                                        let k1 = chave.clone();
                                        let k2 = chave.clone();
                                        let o1 = o.clone();
                                        let o2 = o.clone();
                                        let marcada = move || valores.with(|m| m.get(&k1).is_some_and(|t| t.split(';').any(|p| p.trim() == o1)));
                                        let (m1, m2, m3) = (marcada.clone(), marcada.clone(), marcada);
                                        view! {
                                            <button type="button" class="opcao-grande" class:marcada=m1
                                                aria-pressed=move || m2().to_string()
                                                on:click=move |_| valores.update(|m| {
                                                    if varias {
                                                        let mut v: Vec<String> = m.get(&k2).map(|t| t.split(';').map(|p| p.trim().to_owned()).filter(|p| !p.is_empty()).collect()).unwrap_or_default();
                                                        if let Some(p) = v.iter().position(|x| *x == o2) { v.remove(p); } else { v.push(o2.clone()); }
                                                        m.insert(k2.clone(), v.join("; "));
                                                    } else {
                                                        m.insert(k2.clone(), o2.clone());
                                                    }
                                                })>
                                                {move || if m3() { format!("✔ {o}") } else { o.clone() }}
                                            </button>
                                        }
                                    }).collect::<Vec<_>>()}
                                </div>
                                {varias.then(|| view! { <p class="meta">"Pode tocar em mais de uma."</p> })}
                            }.into_any()
                        }}
                        {sugestao.map(|g| {
                            let k = chave.clone();
                            view! {
                                <button type="button" class="botao" title="dado pessoal: só entra porque você tocou"
                                    on:click=move |_| valores.update(|m| { m.insert(k.clone(), g.clone()); })>
                                    "🔒 Usar o meu (guardado)"
                                </button>
                            }
                        })}
                        <button type="button" class="botao grande" aria-label="Responder falando" on:click=falar>"🎙️ Responder falando"</button>
                        <p class="meta" role="status">{move || ouvindo.get()}</p>
                        <div class="navegar">
                            <button type="button" class="botao" disabled=pos == 0
                                on:click=move |_| passo.set(Passo::Pergunta(pos.saturating_sub(1)))>"◀ Voltar"</button>
                            <button type="button" class="botao primario grande" on:click=move |_| proxima()>
                                {move || if tem_resposta() { "Próxima ▶" } else { "Pular ▶" }}
                            </button>
                        </div>
                    }.into_any()
                }
                Passo::Revisar => {
                    let campos = visao.with(|v| v.as_ref().map(|v| v.plano.formulario.campos.clone()).unwrap_or_default());
                    let fila_v = fila.get();
                    let sem_obrig = campos.iter().filter(|c| c.obrigatorio && valores.with(|m| m.get(&c.chave).is_none_or(|t| t.trim().is_empty()))).count();
                    view! {
                        <p class="fala-ia">"Confira as respostas. Toque em ✏️ para mudar uma."</p>
                        <ul class="revisao">
                            {campos.into_iter().enumerate().map(|(i, c)| {
                                let k = c.chave.clone();
                                let resp = valores.with(|m| m.get(&k).cloned().unwrap_or_default());
                                let vazia = resp.trim().is_empty();
                                let pos = fila_v.iter().position(|x| *x == i);
                                view! {
                                    <li class:falta=vazia && c.obrigatorio>
                                        <span class="rev-pergunta">{c.rotulo.clone()}</span>
                                        <span class="rev-resposta">{if vazia { if c.obrigatorio { "⚠️ falta (obrigatória)".to_owned() } else { "— (em branco)".to_owned() } } else { resp }}</span>
                                        {pos.map(|p| view! {
                                            <button type="button" class="botao" aria-label=format!("Mudar a resposta de {}", c.rotulo)
                                                on:click=move |_| passo.set(Passo::Pergunta(p))>"✏️"</button>
                                        })}
                                    </li>
                                }
                            }).collect::<Vec<_>>()}
                        </ul>
                        {(sem_obrig > 0).then(|| view! {
                            <p class="aviso-amarelo">{format!("⚠️ {sem_obrig} obrigatória(s) sem resposta: o formulário não deixa enviar sem elas.")}</p>
                        })}
                        <button class="botao primario grande" disabled=move || ocupado.get() on:click=move |_| preencher()>
                            {move || if ocupado.get() { "✍️ Preenchendo… olhe a página" } else { "✍️ Preencher na página" }}
                        </button>
                        <p class="meta">"Você vai ver cada resposta entrando na página. Eu não envio."</p>
                    }.into_any()
                }
                Passo::Feito => {
                    let guardaveis = novas_guardaveis().len();
                    view! {
                        <p class="fala-ia">"✅ " {move || aviso.get()}</p>
                        <p class="fala-ia destaque">"Agora é com você: confira a página e toque em ENVIAR, no fim do formulário."</p>
                        {(guardaveis > 0).then(|| view! {
                            <Show when=move || !guardou.get() fallback=|| view! { <p class="meta">"💾 Guardado (cifrado, só neste aparelho). No próximo cadastro eu já sei."</p> }>
                                <button class="botao grande" on:click=guardar>
                                    {format!("💾 Guardar {guardaveis} resposta(s) para o próximo cadastro")}
                                </button>
                            </Show>
                        })}
                        <button class="botao" on:click=move |_| passo.set(Passo::Revisar)>"◀ Voltar às respostas"</button>
                    }.into_any()
                }
            }}
            {move || (passo.get() == Passo::Revisar && !aviso.get().is_empty()).then(|| view! { <p class="meta" role="status">{aviso.get()}</p> })}
            <button type="button" class="botao link-chat" on:click=move |_| ver_chat.update(|v| *v = !*v)>
                {move || if ver_chat.get() { "▴ Fechar a conversa" } else { "💬 Tenho uma dúvida" }}
            </button>
            <Show when=move || ver_chat.get()>
                <ChatLateral sistema=sistema.clone() cabeca=false/>
            </Show>
        </section>
    }
}

/// Preencher o formulário aberto no navegador do Ordoc.
#[component]
pub fn PreencherFormulario(#[prop(optional)] lateral: bool) -> impl IntoView {
    let (visao, set_visao) = signal::<Option<Visao>>(None);
    let valores = RwSignal::new(BTreeMap::<String, String>::new());
    let (perguntas, set_perguntas) = signal::<Vec<String>>(Vec::new());
    let (resposta, set_resposta) = signal(String::new());
    let (aviso, set_aviso) = signal(String::new());
    let ocupado = RwSignal::new(false);
    let ler_agora = move || {
        ocupado.set(true);
        set_aviso.set("Lendo as perguntas do formulário aberto…".into());
        spawn_local(async move {
            match chamar::<Visao>("formulario_ler", Nada {}).await {
                Ok(v) => {
                    valores.set(v.preenchimento.valores.iter().map(|(k, x)| (k.clone(), x.texto.clone())).collect());
                    set_perguntas.set(v.perguntas.clone());
                    let n = v.plano.formulario.campos.len();
                    let sabia = v.preenchimento.valores.len();
                    set_aviso.set(format!("{n} pergunta(s); {sabia} já preenchida(s) com Meus dados. Confira e responda o resto."));
                    set_visao.set(Some(v));
                }
                Err(e) => set_aviso.set(e),
            }
            ocupado.set(false);
        });
    };
    let ler = move |_: leptos::ev::MouseEvent| ler_agora();
    // o botão da página do formulário pediu: lê sozinho, uma vez por toque
    // só o painel ao lado da página atende o botão (o cartão de Oportunidades não lê sozinho); se já leu, não lê de novo
    // (as respostas digitadas ficam) — "↻ Ler de novo" faz isso de propósito
    if let (true, Some(AutoLer { pedido, feito })) = (lateral, use_context::<AutoLer>()) {
        Effect::new(move |_| {
            let p = pedido.get();
            if p > feito.get_untracked() {
                feito.set(p);
                if visao.get_untracked().is_none() {
                    ler_agora();
                }
            }
        });
    }
    let modo = use_context::<ModoLateral>();
    let lado = move |sim: bool| spawn_local(async move { let _ = chamar::<()>("portal_lateral", ArgsLateral { sim }).await; });
    let estado = move || {
        if ocupado.get() {
            "🤔 Pensando…".to_owned()
        } else if visao.get().is_none() {
            "Pronto para ler o formulário".to_owned()
        } else if !perguntas.get().is_empty() {
            "💬 Esperando suas respostas".to_owned()
        } else {
            "✅ Pronto: confira e preencha".to_owned()
        }
    };
    let entender = move |_| {
        let Some(v) = visao.get_untracked() else { return };
        let atual = Preench {
            valores: valores.get_untracked().into_iter().filter(|(_, t)| !t.trim().is_empty()).map(|(k, t)| (k, ValorV { texto: t, confianca: 1.0, trecho: String::new() })).collect(),
            ..Default::default()
        };
        #[derive(Serialize)]
        struct Args { plano: Plano, atual: Preench, texto: String }
        let texto = resposta.get_untracked();
        spawn_local(async move {
            match chamar::<(Preench, Vec<String>)>("formulario_entender", Args { plano: v.plano.clone(), atual, texto }).await {
                Ok((p, q)) => {
                    valores.update(|m| for (k, x) in p.valores { m.insert(k, x.texto); });
                    set_perguntas.set(q);
                    set_resposta.set(String::new());
                }
                Err(e) => set_aviso.set(e),
            }
        });
    };
    let preencher = move |_| {
        let Some(v) = visao.get_untracked() else { return };
        #[derive(Serialize)]
        struct Args { pagina: Value, valores: BTreeMap<String, String> }
        ocupado.set(true);
        let vals = valores.get_untracked();
        spawn_local(async move {
            match chamar::<Resultado>("formulario_preencher", Args { pagina: v.pagina.clone(), valores: vals }).await {
                Ok(r) => set_aviso.set(format!(
                    "{} campo(s) preenchido(s) na página{}{}. Confira na página e toque em ENVIAR você mesmo.",
                    r.preenchidos,
                    if r.nao_achados.is_empty() { String::new() } else { format!("; {} não achado(s): preencha na página", r.nao_achados.len()) },
                    if r.arquivos_para_voce == 0 { String::new() } else { format!("; {} arquivo(s) para você anexar", r.arquivos_para_voce) },
                )),
                Err(e) => set_aviso.set(e),
            }
            ocupado.set(false);
        });
    };
    view! {
        <section class="cartao preencher-form" class:no-lado=lateral>
            {if lateral {
                view! {
                    <div class="cabeca-lateral">
                        <strong>"🤖 Univo-Ordoc"</strong>
                        <span class="estado-ia" role="status">{estado}</span>
                        <button class="botao" title="Minimizar: a página volta a ocupar a tela (o botão da página reabre)"
                            on:click=move |_| lado(false)>"▾ Minimizar"</button>
                        <button class="botao" aria-label="Fechar o assistente"
                            on:click=move |_| { lado(false); if let Some(m) = modo { m.0.set(false); } }>"✕"</button>
                    </div>
                }.into_any()
            } else {
                view! {
                    <h3>"✍️ Preencher com o Ordoc"</h3>
                    <p class="explica">"Mais fácil: na página do formulário, toque em \"✍️ Preencher com o Ordoc\" (barra de cima). Ou leia daqui, com o formulário aberto no navegador do Ordoc. Quem envia é você."</p>
                }.into_any()
            }}
            <button class="botao primario" disabled=move || ocupado.get() on:click=ler>
                {move || if visao.get().is_some() { "↻ Ler de novo" } else { "Ler o formulário aberto" }}
            </button>
            {move || visao.get().map(|v| {
                let campos = v.plano.formulario.campos.clone();
                let sugestoes = v.sugestoes.clone();
                let arquivos = v.plano.arquivos.clone();
                view! {
                    <div class="campos-form">
                        {campos.into_iter().map(|c| {
                            let chave = c.chave.clone();
                            let chave_in = c.chave.clone();
                            let ops = opcoes(&c);
                            let tipo = tipo_input(&c);
                            let rot = format!("{}{}", c.rotulo, if c.obrigatorio { " *" } else { "" });
                            view! {
                                <label class="campo-dado" class:falta=move || valores.get().get(&chave).is_none_or(|t| t.trim().is_empty())>
                                    <span>{rot}</span>
                                    {if ops.is_empty() {
                                        view! {
                                            <input type=tipo prop:value={let k = chave_in.clone(); move || valores.get().get(&k).cloned().unwrap_or_default()}
                                                on:input={let k = chave_in.clone(); move |ev| { let t = event_target_value(&ev); valores.update(|m| { m.insert(k.clone(), t); }); }}/>
                                        }.into_any()
                                    } else {
                                        let k1 = chave_in.clone();
                                        let k2 = chave_in.clone();
                                        view! {
                                            <select prop:value=move || valores.get().get(&k1).cloned().unwrap_or_default()
                                                on:change=move |ev| { let t = event_target_value(&ev); valores.update(|m| { m.insert(k2.clone(), t); }); }>
                                                <option value="">"(escolha)"</option>
                                                {ops.into_iter().map(|o| view! { <option value=o.clone()>{o.clone()}</option> }).collect::<Vec<_>>()}
                                            </select>
                                        }.into_any()
                                    }}
                                    {(!c.ajuda.is_empty()).then(|| view! { <small class="meta">{c.ajuda.clone()}</small> })}
                                    {sugestoes.get(&c.chave).cloned().map(|guardado| {
                                        let k = c.chave.clone();
                                        let k2 = c.chave.clone();
                                        view! {
                                            <Show when=move || valores.get().get(&k).is_none_or(|t| t.trim().is_empty())>
                                                <button type="button" class="chip" title="dado sensível: só entra se você tocar"
                                                    on:click={let g = guardado.clone(); let k2 = k2.clone(); move |_| valores.update(|m| { m.insert(k2.clone(), g.clone()); })}>
                                                    "🔒 Usar o meu (guardado)"
                                                </button>
                                            </Show>
                                        }
                                    })}
                                </label>
                            }
                        }).collect::<Vec<_>>()}
                    </div>
                    {(!arquivos.is_empty()).then(|| view! {
                        <p class="meta">{format!("Anexe você na página: {}", arquivos.join(", "))}</p>
                    })}
                }
            })}
            {move || (!perguntas.get().is_empty()).then(|| view! {
                <div class="falta-responder">
                    <p class="explica">"Falta responder:"</p>
                    <ul>{perguntas.get().into_iter().map(|q| view! { <li>{q}</li> }).collect::<Vec<_>>()}</ul>
                    <textarea placeholder="Responda tudo de uma vez, do seu jeito (ex.: não, manhã e noite, quero ajudar na aplicação)"
                        prop:value=move || resposta.get() on:input=move |ev| set_resposta.set(event_target_value(&ev))></textarea>
                    <button class="botao" on:click=entender>"Entender a resposta"</button>
                </div>
            })}
            <Show when=move || visao.get().is_some()>
                <button class="botao primario" disabled=move || ocupado.get() on:click=preencher>
                    "Preencher na página (você confere e envia)"
                </button>
            </Show>
            <p class="meta" role="status">{move || aviso.get()}</p>
        </section>
    }
}
