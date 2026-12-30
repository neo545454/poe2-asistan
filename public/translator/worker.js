// İngilizceden Türkçeye internetsiz çeviri. Yazılar bu bilgisayardan çıkmaz.
// Mesaj: { id, texts } → { id, texts } ya da { id, error }
const FALLBACKS = {
  int8_prepare_a: "int8PrepareAFallback", int8_prepare_b: "int8PrepareBFallback", int8_prepare_b_from_transposed: "int8PrepareBFromTransposedFallback",
  int8_prepare_b_from_quantized_transposed: "int8PrepareBFromQuantizedTransposedFallback", int8_prepare_bias: "int8PrepareBiasFallback",
  int8_multiply_and_add_bias: "int8MultiplyAndAddBiasFallback", int8_select_columns_of_b: "int8SelectColumnsOfBFallback",
};
const CONFIG = `beam-size: 1
normalize: 1.0
word-penalty: 0
max-length-break: 128
mini-batch-words: 1024
workspace: 128
max-length-factor: 2.0
skip-cost: true
cpu-threads: 0
quiet: true
quiet-translation: true
gemm-precision: int8shiftAlphaAll
alignment: soft
`;
const load = (name) => fetch(name).then((r) => (r.ok ? r.arrayBuffer() : Promise.reject(new Error(`${name}: ${r.status}`))));

const ready = (async () => {
  const [wasm, model, lex, vocab] = await Promise.all(["bergamot-translator-worker.wasm", "model.bin", "lex.bin", "vocab.spm"].map(load));
  const Module = await new Promise((resolve, reject) => {
    const module = {
      print() {}, printErr() {}, onAbort: reject, onRuntimeInitialized: () => resolve(module),
      instantiateWasm(info, accept) {
        const wasm_gemm = Object.fromEntries(Object.entries(FALLBACKS).map(([name, own]) => [name, (...args) => module.asm[own](...args)]));
        WebAssembly.instantiate(wasm, { ...info, wasm_gemm }).then(({ instance }) => accept(instance), reject);
        return {};
      },
    };
    self.Module = module;
    importScripts("bergamot-translator-worker.js");
  });
  const memory = (buffer, align) => {
    const aligned = new Module.AlignedMemory(buffer.byteLength, align);
    aligned.getByteArrayView().set(new Int8Array(buffer));
    return aligned;
  };
  const vocabs = new Module.AlignedMemoryList();
  vocabs.push_back(memory(vocab, 64));
  const service = new Module.BlockingService({ cacheSize: 0 });
  const translator = new Module.TranslationModel(CONFIG, memory(model, 256), memory(lex, 64), vocabs, null);
  return (texts) => {
    const input = new Module.VectorString(), options = new Module.VectorResponseOptions();
    for (const text of texts) {
      input.push_back(text);
      options.push_back({ qualityScores: false, alignment: false, html: false });
    }
    const responses = service.translate(translator, input, options);
    const out = texts.map((_, i) => responses.get(i).getTranslatedText());
    for (const used of [input, options, responses]) used.delete();
    return out;
  };
})();

self.onmessage = async ({ data: { id, texts } }) => {
  try {
    self.postMessage({ id, texts: (await ready)(texts) });
  } catch (error) {
    self.postMessage({ id, error: String(error) });
  }
};
