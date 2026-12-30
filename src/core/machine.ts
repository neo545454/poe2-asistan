/** Resmî Türkçesi bulunamayan yazılar için internetsiz çeviri. Motor yalnızca gerekince açılır, bir süre kullanılmayınca kapanır. */
const IDLE = 3 * 60_000;
/** Motor yanıt vermezse kapatılır. */
const SLOW = 30_000;

let worker: Worker | undefined;
let closing: ReturnType<typeof setTimeout> | undefined;
let serial = 0;
const waiting = new Map<number, { done: (texts: string[]) => void; fail: (error: Error) => void }>();

function close(error = new Error("kapandı")) {
  worker?.terminate();
  worker = undefined;
  for (const { fail } of waiting.values()) fail(error);
  waiting.clear();
}

export function machineTranslate(texts: string[]): Promise<string[]> {
  if (!worker) {
    worker = new Worker("/translator/worker.js");
    worker.onerror = (e) => close(new Error(e.message));
    worker.onmessage = ({ data: { id, texts, error } }) => {
      const request = waiting.get(id);
      waiting.delete(id);
      if (error) request?.fail(new Error(error));
      else request?.done(texts);
      if (!waiting.size) schedule(IDLE);
    };
  }
  schedule(SLOW);
  const id = ++serial;
  return new Promise((done, fail) => {
    waiting.set(id, { done, fail });
    worker!.postMessage({ id, texts });
  });
}

function schedule(time: number) {
  clearTimeout(closing);
  closing = setTimeout(close, time);
}

/** Türkçe yazı ve anlamsız kırıntı çevrilmeye çalışılmaz. */
export const isTranslatable = (text: string) => !/[ığşİĞŞ]/.test(text) && (text.match(/[a-z]/gi)?.length ?? 0) >= Math.max(3, text.length * 0.5);
