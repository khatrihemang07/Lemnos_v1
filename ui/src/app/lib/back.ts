// One history entry per open layer, so Android's back closes the top one.
export type Steps = {
  push(depth: number): void;
  back(count: number): void;
  listen(to: (depth: number) => void): void;
};

export const browserSteps = (): Steps => {
  // A reload keeps the old entry's state; this page starts with no layer open.
  history.replaceState({ d: 0 }, '');
  return {
    push: (d) => history.pushState({ d }, ''),
    back: (n) => history.go(-n),
    listen: (to) => addEventListener('popstate', (e) => to(e.state?.d || 0)),
  };
};

export class Back {
  #layers: (() => void)[] = [];
  #depth = 0;
  #busy = false;

  constructor(private steps: Steps = browserSteps()) {
    steps.listen((d) => {
      this.#depth = d;
      if (this.#busy) {
        this.#busy = false;
        this.#sync();
        return;
      }
      while (this.#layers.length > d) this.#layers.pop()!();
    });
  }

  /**
   * `close` is for the system's back. Returns what a layer calls once it has left the screen
   * by itself, which only takes its history entry away.
   */
  push(close: () => void): () => void {
    this.#layers.push(close);
    this.#sync();
    return () => {
      const i = this.#layers.indexOf(close);
      if (i < 0) return;
      this.#layers.splice(i, 1);
      this.#sync();
    };
  }

  #sync(): void {
    if (this.#busy) return;
    while (this.#depth < this.#layers.length) this.steps.push(++this.#depth);
    if (this.#depth > this.#layers.length) {
      this.#busy = true;
      this.steps.back(this.#depth - this.#layers.length);
    }
  }
}
