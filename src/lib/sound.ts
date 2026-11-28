/**
 * Lightweight Web Audio synthesizer for gentle, non-jarring desktop pet chimes.
 * Zero external audio files needed for default alerts.
 */
export function playGentleChime(kind: string | null, volume: number): void {
  if (typeof window === "undefined" || volume <= 0) return;
  const AudioCtx =
    window.AudioContext ||
    (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
  if (!AudioCtx) return;

  try {
    const ctx = new AudioCtx();
    const now = ctx.currentTime;
    const gain = ctx.createGain();
    gain.connect(ctx.destination);

    const notes: Record<string, number[]> = {
      done: [523.25, 659.25, 783.99],      // Warm C5-E5-G5 arpeggio
      approval: [587.33, 880.0],           // Gentle D5-A5 ping
      error: [311.13, 277.18],             // Soft low double tone
      break: [440.0, 554.37, 659.25],      // Calm A-major sigh
    };
    const freqs = notes[kind ?? "done"] ?? notes.done;
    const clampedVol = Math.min(Math.max(volume, 0.05), 1) * 0.14;

    freqs.forEach((freq, idx) => {
      const osc = ctx.createOscillator();
      const noteGain = ctx.createGain();
      osc.type = "sine";
      osc.frequency.setValueAtTime(freq, now + idx * 0.1);
      noteGain.gain.setValueAtTime(0.0001, now + idx * 0.1);
      noteGain.gain.exponentialRampToValueAtTime(clampedVol, now + idx * 0.1 + 0.02);
      noteGain.gain.exponentialRampToValueAtTime(0.0001, now + idx * 0.1 + 0.28);
      osc.connect(noteGain);
      noteGain.connect(gain);
      osc.start(now + idx * 0.1);
      osc.stop(now + idx * 0.1 + 0.3);
    });

    setTimeout(() => {
      ctx.close().catch(() => {});
    }, 900);
  } catch {
    // Ignore autoplay or headless audio restrictions
  }
}
