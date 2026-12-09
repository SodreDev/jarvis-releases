// A janela da fatia 1: manda a fala como foi digitada e mostra a resposta em streaming.
"use strict";

const { invoke, Channel } = window.__TAURI__.core;

const texto = document.querySelector("#texto");
const resposta = document.querySelector("#resposta");
const estado = document.querySelector("#estado");

const MOTIVOS = {
  fim_do_turno: "",
  cancelado: "interrompido",
  limite_de_tokens: "o modelo bateu o limite de tokens",
  limite_de_pedidos: "o agente bateu o limite de pedidos",
  recusa: "o modelo recusou",
};

function mostrarFerramenta(titulo, situacao) {
  const linha = document.createElement("span");
  linha.className = "ferramenta";
  linha.textContent = `⚙ ${titulo}${situacao ? ` (${situacao})` : ""}`;
  resposta.append(linha);
}

// Só o turno mais novo mexe na tela: o que foi interrompido ainda manda o fim dele.
let turnoAtual = 0;

async function falar(fala) {
  const meu = ++turnoAtual;
  resposta.textContent = "";
  estado.textContent = "pensando…";
  const canal = new Channel();
  canal.onmessage = (m) => {
    if (meu !== turnoAtual) {
      return;
    }
    switch (m.tipo) {
      case "texto":
        estado.textContent = "";
        resposta.append(document.createTextNode(m.dados));
        break;
      case "ferramenta":
        mostrarFerramenta(m.dados.titulo, m.dados.estado);
        break;
      case "fim":
        estado.textContent = m.dados.motivo in MOTIVOS ? MOTIVOS[m.dados.motivo] : m.dados.motivo;
        break;
      case "caiu":
        estado.textContent = `o cérebro caiu: ${m.dados}`;
        break;
      case "erro":
        estado.textContent = m.dados;
        break;
      default:
        break;
    }
  };
  try {
    await invoke("falar", { texto: fala, canal });
  } catch (e) {
    if (meu === turnoAtual) {
      estado.textContent = String(e);
    }
  }
}

document.querySelector("#fala").addEventListener("submit", (ev) => {
  ev.preventDefault();
  const fala = texto.value;
  if (fala.length === 0) {
    return;
  }
  texto.value = "";
  void falar(fala);
});

texto.addEventListener("keydown", (ev) => {
  if (ev.key === "Enter" && !ev.shiftKey && !ev.isComposing) {
    ev.preventDefault();
    document.querySelector("#fala").requestSubmit();
  }
});

document.querySelector("#parar").addEventListener("click", () => {
  invoke("interromper").catch((e) => {
    estado.textContent = String(e);
  });
});

invoke("nome_do_cerebro").then((nome) => {
  document.querySelector("#cerebro").textContent = `cérebro: ${nome}`;
});
