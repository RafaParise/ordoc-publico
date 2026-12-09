//! Tarefas em segundo plano: o que demora (ler a SED, conferir e lançar no Diário) corre sem prender a tela. Uma
//! faixa no topo mostra cada tarefa com a barra de progresso (evento `progresso` do back) e, ao terminar, um aviso
//! com "Ver" que leva à tela do resultado. O professor continua usando o app enquanto isso.

use std::time::Duration;

use leptos::prelude::*;

use crate::Tela;

/// Texto do cartão enquanto a leitura corre em segundo plano.
pub const EM_FUNDO: &str = "Lendo em segundo plano: a faixa no topo mostra o andamento e avisa quando terminar. Pode usar o app.";

#[derive(Debug, Clone, PartialEq)]
pub struct Tarefa {
    pub id: String,
    pub titulo: String,
    pub etapa: String,
    pub feitos: usize,
    pub total: usize,
    /// `Some((deu_certo, mensagem))` quando terminou.
    pub fim: Option<(bool, String)>,
    pub tela: Tela,
    /// Comando do back (vazio nas tarefas montadas à mão, como as do Diário).
    pub comando: &'static str,
    /// Quando começou (ms do relógio do aparelho), para a estimativa "~%" das leituras sem etapas.
    pub inicio_ms: f64,
}

/// Chave da duração guardada (por comando; nas tarefas montadas à mão, pelo título).
fn chave_duracao(x: &Tarefa) -> String {
    format!("ordoc.duracao.{}", if x.comando.is_empty() { x.titulo.as_str() } else { x.comando })
}

fn armazenamento() -> Option<web_sys::Storage> {
    web_sys::window().and_then(|w| w.local_storage().ok().flatten())
}

/// Quanto a mesma leitura levou da última vez que deu certo (ms).
fn duracao_anterior(x: &Tarefa) -> Option<f64> {
    armazenamento()?.get_item(&chave_duracao(x)).ok().flatten()?.parse().ok()
}

/// Cor do andamento (pedido de 28/11/2026): enche vermelho, depois amarelo, depois verde até 100%.
pub fn cor_progresso(p: u32) -> (&'static str, &'static str) {
    if p >= 80 {
        ("prog-verde", "#10B981")
    } else if p >= 40 {
        ("prog-amarela", "#F59E0B")
    } else {
        ("prog-vermelha", "#EF4444")
    }
}

/// Progresso em % e se é exato: com etapas, a conta delas; sem etapas, ~ pelo tempo da última vez (no máximo 95%).
pub fn progresso_de(x: &Tarefa, agora_ms: f64) -> Option<(u32, bool)> {
    if x.total > 0 {
        return Some((u32::try_from(x.feitos.min(x.total) * 100 / x.total).unwrap_or(100), true));
    }
    let antes = duracao_anterior(x).filter(|d| *d > 500.0)?;
    let p = ((agora_ms - x.inicio_ms).max(0.0) / antes * 100.0).min(95.0);
    Some((p as u32, false))
}

/// "Algum destes comandos está correndo?", lido direto da lista global (que vive o app inteiro). Sem `Signal::derive`:
/// o sinal derivado morria junto com o cartão e a leitura dele, no desmontar da tela, derrubava a interface inteira
/// ("reactive value already disposed", 19/11 no A12).
#[derive(Clone, Copy)]
pub struct Rodando {
    lista: RwSignal<Vec<Tarefa>>,
    comandos: &'static [&'static str],
}

impl Rodando {
    pub fn get(&self) -> bool {
        let c = self.comandos;
        self.lista.try_with(|l| l.iter().any(|x| x.fim.is_none() && c.contains(&x.comando))).unwrap_or(false)
    }
}

#[derive(Clone, Copy)]
pub struct Tarefas {
    lista: RwSignal<Vec<Tarefa>>,
    proxima: StoredValue<u32>,
    /// A faixa encolhida numa pílula no canto (não atrapalha usar o app).
    minimizada: RwSignal<bool>,
    /// Relógio de 1 s enquanto há tarefa correndo (redesenha a % estimada).
    agora_ms: RwSignal<f64>,
}

impl Tarefas {
    /// Cria a lista e passa a ouvir o andamento que o back emite.
    pub fn nova() -> Self {
        let minimizada =
            RwSignal::new(armazenamento().and_then(|s| s.get_item("ordoc.faixa.minimizada").ok().flatten()).is_some_and(|v| v == "1"));
        let t = Tarefas {
            lista: RwSignal::new(Vec::new()),
            proxima: StoredValue::new(1),
            minimizada,
            agora_ms: RwSignal::new(js_sys::Date::now()),
        };
        let (lista, agora) = (t.lista, t.agora_ms);
        set_interval(
            move || {
                if lista.with_untracked(|l| l.iter().any(|x| x.fim.is_none())) {
                    agora.set(js_sys::Date::now());
                }
            },
            Duration::from_secs(1),
        );
        crate::ponte::ouvir("progresso", move |v| {
            let id = v.get("tarefa").and_then(|x| x.as_str()).unwrap_or_default().to_owned();
            let etapa = v.get("etapa").and_then(|x| x.as_str()).unwrap_or_default().to_owned();
            let n = |c: &str| v.get(c).and_then(serde_json::Value::as_u64).and_then(|x| usize::try_from(x).ok()).unwrap_or(0);
            let (feitos, total) = (n("feitos"), n("total"));
            t.lista.update(|l| {
                if let Some(x) = l.iter_mut().find(|x| x.id == id && x.fim.is_none()) {
                    x.etapa = etapa;
                    x.feitos = feitos;
                    x.total = total;
                }
            });
        });
        t
    }

    /// Começa uma tarefa e devolve o id que vai ao back (`tarefa`) para casar o andamento.
    pub fn iniciar(&self, titulo: &str, etapa: &str, tela: Tela) -> String {
        let n = self.proxima.get_value();
        self.proxima.set_value(n + 1);
        let id = format!("t{n}");
        let nova = Tarefa {
            id: id.clone(),
            titulo: titulo.into(),
            etapa: etapa.into(),
            feitos: 0,
            total: 0,
            fim: None,
            tela,
            comando: "",
            inicio_ms: js_sys::Date::now(),
        };
        self.lista.update(|l| l.push(nova));
        id
    }

    /// Tira da faixa as tarefas AINDA CORRENDO com este título (ex.: a leitura de um dia que saiu da tela: o back pula
    /// a velha quando chega a vez dela; o fim dela depois não acha a tarefa e não mostra nada). 29/11/2026: eram 3
    /// "Aulas do dia" no canto, uma por toque na seta do dia.
    pub fn descartar_correndo(&self, titulo: &str) {
        self.lista.update(|l| l.retain(|x| x.fim.is_some() || x.titulo != titulo));
    }

    /// Algum destes comandos está correndo agora (para travar o botão e mostrar "Lendo…" mesmo depois de trocar de
    /// tela e voltar).
    pub fn rodando(&self, comandos: &'static [&'static str]) -> Rodando {
        Rodando { lista: self.lista, comandos }
    }

    /// Roda um comando do back em segundo plano: manda `tarefa` (o back avisa o andamento e espera a vez do portal),
    /// mostra o aviso no fim e entrega o resultado a `depois`. Se o mesmo comando já está correndo, não começa outro.
    pub fn rodar<T: serde::de::DeserializeOwned + 'static>(
        &self,
        titulo: &str,
        etapa: &str,
        tela: Tela,
        comando: &'static str,
        resumo: impl Fn(&T) -> String + 'static,
        depois: impl FnOnce(Result<T, String>) + 'static,
    ) {
        self.rodar_com(titulo, etapa, tela, comando, serde_json::json!({}), resumo, depois);
    }

    /// Igual a [`Tarefas::rodar`], com os argumentos do comando (um objeto; `tarefa` entra junto).
    #[allow(clippy::too_many_arguments)]
    pub fn rodar_com<T: serde::de::DeserializeOwned + 'static>(
        &self,
        titulo: &str,
        etapa: &str,
        tela: Tela,
        comando: &'static str,
        mut args: serde_json::Value,
        resumo: impl Fn(&T) -> String + 'static,
        depois: impl FnOnce(Result<T, String>) + 'static,
    ) {
        if self.lista.with_untracked(|l| l.iter().any(|x| x.fim.is_none() && x.comando == comando)) {
            return;
        }
        let id = self.iniciar(titulo, etapa, tela);
        self.lista.update(|l| {
            if let Some(x) = l.iter_mut().find(|x| x.id == id) {
                x.comando = comando;
            }
        });
        if let Some(o) = args.as_object_mut() {
            o.insert("tarefa".into(), serde_json::Value::String(id.clone()));
        }
        let t = *self;
        leptos::task::spawn_local(async move {
            let r = crate::ponte::chamar::<T>(comando, args).await;
            match &r {
                Ok(v) => t.terminar(&id, true, resumo(v)),
                Err(e) => t.terminar(&id, false, e.clone()),
            }
            depois(r);
        });
    }

    /// Fecha a tarefa com o aviso. 28/11/2026: o aviso NÃO some sozinho (sumir empurrava a tela para cima de repente
    /// e o professor tocava no botão errado, ex.: "Pôr em dia" no lugar da seta do dia). O aviso novo de mesmo título
    /// troca o antigo e ficam no máximo 2; o ✕ fecha na hora.
    pub fn terminar(&self, id: &str, ok: bool, mensagem: impl Into<String>) {
        let m = mensagem.into();
        self.lista.update(|l| {
            let mut titulo = None;
            if let Some(x) = l.iter_mut().find(|x| x.id == id) {
                // deu certo: guarda quanto levou, para a próxima vez estimar a %
                if ok {
                    if let Some(s) = armazenamento() {
                        let _ = s.set_item(&chave_duracao(x), &format!("{:.0}", js_sys::Date::now() - x.inicio_ms));
                    }
                }
                x.fim = Some((ok, m));
                titulo = Some(x.titulo.clone());
            }
            if let Some(t) = titulo {
                l.retain(|x| x.id == id || x.fim.is_none() || x.titulo != t);
            }
            aparar_avisos(l, 2);
        });
    }
}

/// Deixa só os `max` avisos (tarefas terminadas) mais novos; as que ainda correm ficam todas.
fn aparar_avisos(l: &mut Vec<Tarefa>, max: usize) {
    let fim: Vec<usize> = l.iter().enumerate().filter(|(_, x)| x.fim.is_some()).map(|(i, _)| i).collect();
    if fim.len() > max {
        let tirar: Vec<usize> = fim[..fim.len() - max].to_vec();
        let mut i = 0;
        l.retain(|_| {
            let fica = !tirar.contains(&i);
            i += 1;
            fica
        });
    }
}

/// Faixa de tarefas (topo da área de conteúdo): cada leitura com a barra e a %, e "Minimizar", que encolhe tudo numa
/// pílula no canto (nome + anel de progresso) para o professor seguir usando o app; tocar na pílula abre de novo.
#[component]
pub fn FaixaTarefas() -> impl IntoView {
    let t = expect_context::<Tarefas>();
    let ir = use_context::<WriteSignal<Tela>>();
    let minimizar = move |sim: bool| {
        t.minimizada.set(sim);
        if let Some(s) = armazenamento() {
            let _ = s.set_item("ordoc.faixa.minimizada", if sim { "1" } else { "0" });
        }
    };
    let correndo = move || t.lista.with(|l| l.iter().filter(|x| x.fim.is_none()).cloned().collect::<Vec<_>>());
    // 28/11/2026 (Rafael): rolou a tela para baixo = a faixa some de vista e aparecem os balões redondos com a %;
    // voltou ao topo = a faixa de novo. Escuta a rolagem de qualquer área da tela (captura).
    let rolou = RwSignal::new(false);
    {
        use wasm_bindgen::JsCast;
        let cb = wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::Event)>::new(move |ev: web_sys::Event| {
            let y = ev
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                .map(|e| e.scroll_top())
                .unwrap_or_else(|| window().scroll_y().unwrap_or(0.0) as i32);
            let r = y > 120;
            if rolou.try_get_untracked() != Some(r) {
                let _ = rolou.try_set(r);
            }
        });
        let _ = document().add_event_listener_with_callback_and_bool("scroll", cb.as_ref().unchecked_ref(), true);
        cb.forget();
    }
    let avisos = move || t.lista.with(|l| l.iter().filter(|x| x.fim.is_some()).cloned().collect::<Vec<_>>());
    let texto_pct = move |x: &Tarefa| match progresso_de(x, t.agora_ms.get()) {
        Some((p, true)) => format!("{p}%"),
        // estimativa pelo tempo da última vez: passou dela, não "trava" em 95% (28/11/2026)
        Some((p, false)) if p >= 95 => "quase… ainda lendo".to_owned(),
        Some((p, false)) => format!("~{p}%"),
        None => format!("{} s", ((t.agora_ms.get() - x.inicio_ms) / 1000.0).max(0.0) as u64),
    };
    view! {
        <div class="tarefas" aria-live="polite">
            // aberta: uma linha por leitura, com a barra
            {move || (!t.minimizada.get() && !correndo().is_empty()).then(|| view! {
                <div class="tarefas-topo">
                    <span>{move || {
                        let n = correndo().len();
                        if n > 2 { format!("Carregando ({n}) · +{} na fila", n - 2) } else { format!("Carregando ({n})") }
                    }}</span>
                    <button class="chip" on:click=move |_| minimizar(true)>"Minimizar"</button>
                </div>
            })}
            // no máximo 2 linhas (as outras aparecem como "+N" no topo): a faixa nunca cobre a tela
            {move || (!t.minimizada.get()).then(|| correndo().into_iter().take(2).map(|x| {
                let pct = progresso_de(&x, t.agora_ms.get());
                let rotulo = texto_pct(&x);
                let extra = if x.total > 0 { format!(" · {} de {}", x.feitos.min(x.total), x.total) } else { String::new() };
                view! {
                    <div class="tarefa">
                        <div class="tarefa-txt">
                            <b>{x.titulo.clone()}</b>
                            <span>{x.etapa.clone()}</span>
                            <span class="mono">{format!("{rotulo}{extra}")}</span>
                        </div>
                        {match pct {
                            Some((p, _)) => view! { <progress class=format!("barra-tarefa {}", cor_progresso(p).0) max="100" value=p.to_string()></progress> }.into_any(),
                            None => view! { <progress></progress> }.into_any(),
                        }}
                    </div>
                }
            }).collect::<Vec<_>>())}
            {move || avisos().into_iter().map(|x| {
                let (id, tela) = (x.id.clone(), x.tela);
                let (ok, msg) = x.fim.clone().unwrap_or((true, String::new()));
                view! {
                    <div class="tarefa aviso" class:falhou=!ok>
                        <div class="tarefa-txt">
                            <b>{if ok { "✓ " } else { "✕ " }}{x.titulo.clone()}</b>
                            <span>{msg}</span>
                        </div>
                        <button class="chip" on:click=move |_| { if let Some(ir) = ir { ir.set(tela); } }>"Ver"</button>
                        <button class="chip" title="fechar" on:click=move |_| t.lista.update(|l| l.retain(|y| y.id != id))>"✕"</button>
                    </div>
                }
            }).collect::<Vec<_>>()}
        </div>
        // minimizada: pílulas no canto, cada uma com o nome e o anel de progresso; tocar abre a faixa de novo
        {move || ((t.minimizada.get() || rolou.get()) && !correndo().is_empty()).then(|| view! {
            <div class="pilulas">
                {correndo().into_iter().map(|x| {
                    let p = progresso_de(&x, t.agora_ms.get()).map(|(p, _)| p);
                    let rotulo = texto_pct(&x);
                    // dentro do anel só cabe texto curto (29/11/2026: "quase… ainda lendo" vazava do círculo)
                    let rotulo_anel = if rotulo.starts_with("quase") { "quase".to_owned() } else { rotulo.clone() };
                    let estilo = format!("--p:{};--cor:{}", p.unwrap_or(0), cor_progresso(p.unwrap_or(0)).1);
                    let rotulo_aria = format!("Andamento de {}: {rotulo}. Toque para abrir", x.titulo);
                    view! {
                        <button class="pilula" title="abrir o andamento" aria-label=rotulo_aria on:click=move |_| minimizar(false)>
                            <span class="anel-tarefa" class:girando=p.is_none() style=estilo><span>{rotulo_anel}</span></span>
                            <span class="pilula-nome">{x.titulo.clone()}</span>
                        </button>
                    }
                }).collect::<Vec<_>>()}
            </div>
        })}
    }
}
