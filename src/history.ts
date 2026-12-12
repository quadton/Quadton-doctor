import type { HistoryPoint } from "./types";

/**
 * One one-minute line, kept in a fixed buffer.
 *
 * The snapshot carries at most 61 points. Before this, every card made a new
 * array from the whole history on every tick. Now each line is written into the
 * same buffer, so a tick allocates nothing for the sparklines.
 */
export class Series {
  readonly values: Float32Array;
  /** How many entries of `values` are real. */
  filled = 0;
  private lastAt = -1;

  constructor(readonly capacity = 61) {
    this.values = new Float32Array(capacity);
  }

  /** Rewrite the buffer only when the newest point is new. */
  update(points: HistoryPoint[], pick: (point: HistoryPoint) => number): this {
    if (points.length === 0) {
      this.filled = 0;
      return this;
    }
    const newest = points[points.length - 1];
    if (newest.at === this.lastAt) {
      return this;
    }
    this.lastAt = newest.at;
    const start = Math.max(0, points.length - this.capacity);
    this.filled = points.length - start;
    for (let index = start; index < points.length; index += 1) {
      this.values[index - start] = pick(points[index]);
    }
    return this;
  }
}

const SERIES: Record<string, Series> = {};

/** The one buffer for a named line, made on first use. */
export function series(name: string): Series {
  return (SERIES[name] ??= new Series());
}
