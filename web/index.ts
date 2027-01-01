/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The face of the CINEMA rack (MONITORING → CINEMA): the M419 Cinema Processor (DSP (Digital Signal Processing) Modules Audit 2026-12-13,
 * 2026|59, item 3.7; XTM.WBSps.ca#144; was CIN-1). A matrixed stereo pair (or a multichannel input) to a room of
 * 5.1 … 7.2.4 (user, 2026-12-13: "add the 4 height channels ... make it fully 7.2.4 capable"), per output a DELAY and a
 * LEVEL, pink noise to align the room. The Tap processes (rust/, the 13-channel flow wbs-cinema-out).
 *
 * The first rack:
 * - M419 (two units): the INPUT (red screen, click for the list of flows), MODE (PASSIVE · STEERED · THROUGH, one
 *   lit) and the four steering lamps (L R C S: where the decoder hears the sound; lit = it steers there), FORMAT
 *   (5.1 · 7.1 · 5.1.4 · 7.1.4 · 7.2.4, one lit), SURROUND DELAY (0 … 30 milliseconds), PINK NOISE (a ring: OFF, one output,
 *   or CYCLE round the room's outputs) and its LEVEL on the big knob (the DR knob's barrel, user 2026-12-13).
 * - The outputs in pairs, one unit each (L R · C · LFE1 LFE2 · Lss Rss · Lrs Rrs · Ltf Rtf · Ltr Rtr): the pair's
 *   micro POD-22 bars (meters in pairs), and for each output its name, TRIM (white cap), DELAY (yellow cap, 0 … 50
 *   milliseconds), the noise lamp and MUTE (red, lit = muted). An output the FORMAT does not play is dim.
 * The B-chain is the M419B B-Chain equaliser, its own module (B-Chain-EQ.WBSps.ca): the shell's CINEMA rack
 * (src/views/cinema-view.ts) adds it to this view as a RackPart, the second rack.
 * - The model number M419 top right of each; the brand top left by theme. Without the Tap, the rack is dim.
 */

import { dotName } from '../../src/views/xtm/lib/dot-name';
import { openDotMenu, dotMenuOpenFrom, closeDotMenu, type DotChoice } from '../../src/views/xtm/lib/dot-select';
import { stepHtml, paintStep, stepScreenClick, type StepOption } from '../../src/views/xtm/lib/dot-step';
import { elmaKnobSvg, panelHtml, installKnobDefs, toT, fromT, type Panel, type PanelKnob } from '../../src/modules/insert-rack';
import { knobDragTravel, wheelTravel } from '../../src/modules/knob-drag';
import { Pod22Rack8 } from '../../src/meters/pod22';
import { racks } from '../../src/audio/engine/racks';
import { heldPick, pickWindow } from '../../src/modules/flow-options';
import { cinema, CHANNELS, PAIRS, FORMATS, channelIndex, plays, MAXIMUM_SURROUND_DELAY_MILLISECONDS, MAXIMUM_OUTPUT_DELAY_MILLISECONDS } from './cinema';
import './cinema.css';
import { escapeMarkup } from '../../src/core/escape-markup';

/** The model number top right (DSP audit, WBS (Ward-Beck Systems) styling: M419, free in the M41x range). */
const MODEL = 'M419';
/** The head of every module. */
const top = `<div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>${MODEL}</span></div>`;
/** ' ir-idle' without the Tap: the controls do nothing and the rack is dim. */
const idle = (): string => (cinema.online ? '' : ' ir-idle');
/** The turns of a TRIM or DELAY knob from end to end. */
const TURNS = 10;
/**
 * Gives the angle of a TRIM or DELAY knob: a continuous 10-turn pot, its pointer up at 0 (user, 2026-12-24: "this delay
 * time should be a 10 turn pot ditoo all these trimmers and delays", "10 turn continuous turn pot").
 */
const knobAngle = (value: number, low: number, high: number): number => (Math.max(low, Math.min(high, value)) / (high - low)) * 360 * TURNS;
/**
 * An Elma knob over a range input, its cap by the kind of parameter, as on every new DSP face (user, 2026-12-13: "give
 * the parameters coloured knob caps"): time yellow (SURROUND DELAY, each output's DELAY), level white (each output's TRIM).
 */
/**
 * The silkscreen ring round a knob (user, 2026-12-18: "they should have lines", "on the silk screen"): a line each tenth
 * of a turn, a long one at the top, where 0 is. The knob turns on past it, so the ring has no ends.
 */
const SILK = (() => {
  const at = (degrees: number, radius: number) => { const radians = (degrees * Math.PI) / 180; return `${(radius * Math.sin(radians)).toFixed(2)} ${(-radius * Math.cos(radians)).toFixed(2)}`; };
  const path = Array.from({ length: 10 }, (_, line) => `M${at(line * 36, 17)}L${at(line * 36, line ? 20 : 22)}`).join('');
  return `<svg class="cin-silk-ring" viewBox="-23 -23 46 46" aria-hidden="true"><path d="${path}"/></svg>`;
})();
const knob = (key: string, value: number, low: number, high: number, step: number, label: string, cap: 'yellow' | 'white'): string =>
  `<div class="cin-knob"><div class="cin-dial">${SILK}<div class="wr-pan wr-multiturn" style="--rot:${knobAngle(value, low, high)}deg"><span class="wr-elma ir-knob">${elmaKnobSvg(cap)}</span>
    <input type="range" class="wr-mix-pan" data-cin-knob="${key}" data-turns="${TURNS}" min="${low}" max="${high}" step="${step}" value="${value}" aria-label="${label}" title="${label} (double-click: default)"${cinema.online ? '' : ' disabled'}></div></div>
    <span class="cin-lbl">${label}</span></div>`;
/** A key: lit when `on`. */
const key = (attribute: string, label: string, on: boolean, title: string, red = false): string =>
  `<button type="button" class="wbs-key${red ? ' cin-red' : ''}${on ? ' active' : ''}" ${attribute} aria-pressed="${on}" title="${escapeMarkup(title)}">${label}</button>`;

/**
 * The NOISE LEVEL knob: the big barrel knob of the DR (insert-face.ts `barrel`, the same art and size as the M428's
 * SHIFT, drawn by panelHtml), white cap: a level (user, 2026-12-13: "the pink-noise LEVEL knob should be the same big
 * knob as the DR"). Why: the panel draws it, the drag law (knob-drag.ts) turns it by the same range.
 */
const NOISE_KNOB: PanelKnob = {
  kind: 'knob', key: 'noise_db', label: 'NOISE LEVEL', at: [17, 20], diameter: 18, barrel: true, cap: 'white', minimum: -60, maximum: 0, step: 0.5, unit: 'dBFS',
  ticks: 7, scale: [[-60, '-60'], [-40, '-40'], [-20, '-20'], [0, '0']], fmt: (value: number) => `${value.toFixed(1)} dBFS`,
};
/** The panel of the big knob, its LEVEL silk under it. */
const NOISE_PANEL: Panel = { width: 34, top: 38, bottom: 0, items: [NOISE_KNOB, { kind: 'text', at: [17, 2.5], text: 'LEVEL', size: 2.6 }] };
/** The id of the M419's panel parts (data-ir-mod). */
const MODULE_ID = 'M419';

/** The states of the PINK NOISE ring: OFF, each output the FORMAT plays (the room's order), CYCLE. Why: a ring, not 15 keys (setting rings). */
const noiseOptions = (): StepOption[] => [
  ['off', 'OFF', 'PINK NOISE off', ['OFF', 'NOISE']],
  ...PAIRS.flat().filter((outputName) => plays(cinema.state.format, outputName)).map((outputName): StepOption => [outputName, outputName, `PINK NOISE on ${outputName} alone`, [outputName, 'ALONE']]),
  ['cycle', 'CYCLE', `PINK NOISE round the ${cinema.state.format} room's outputs, 4 s each`, ['CYCLE', 'ROUND']],
];

/** The M419 module (two units). */
function mainHtml(): string {
  const state = cinema.state;
  // A flow that is gone stays picked: its name and GONE, never its id (src/modules/flow-options.ts, XTM (Ward-Beck XTM console) issue 444).
  const name = !cinema.online ? 'NO TAP' : state.input.flow ? pickWindow(state.input.flow, state.input.label, 16, 1).text : 'NO INPUT';
  // An error (each is about the input) shows on the INPUT screen, not on a row of its own: a row moved every other row
  // and pushed the module past its foot (user, 2026-12-31: "The M419 shifts height with every change").
  const screenText = state.error ? state.error.toUpperCase() : name;
  const screenHelp = state.input.flow ? `${state.input.flow}, ${state.input.channels} ch: click to pick` : 'click to pick a flow (Lt / Rt, or 6 … 13 channels for THROUGH)';
  const steer = ['L', 'R', 'C', 'S'].map((letter, steerIndex) => `<span class="cin-steer${(state.steer[steerIndex] ?? 0) > 0.5 ? ' lit' : ''}" title="steering ${letter}: ${Math.round((state.steer[steerIndex] ?? 0) * 100)} %">${letter}</span>`).join('');
  return `<section class="wbs-mod cin-mod cin-main${idle()}" data-rack-units="2" style="--rack-units:2" aria-label="M419 Cinema Processor">${top}
    <div class="wbs-mod-grp" data-title="INPUT"><span class="cin-screen" data-cin-in role="button" tabindex="0" title="${escapeMarkup(state.error ? `${state.error}: ${screenHelp}` : screenHelp)}">${dotName(screenText, 16, '', state.input.flow && !state.error ? 'green' : 'red')}</span><i class="cin-bar" data-cin-bar="in"><i></i></i></div>
    <div class="wbs-mod-grp" data-title="MODE"><div class="cin-keys">${(['passive', 'steered', 'through'] as const).map((mode) => key(`data-cin-mode="${mode}"`, mode.toUpperCase(), state.mode === mode, mode === 'passive' ? 'PASSIVE: L = Lt, R = Rt, C = their sum, S = their difference' : mode === 'steered' ? 'STEERED: what leaks is cancelled, each source in its own channel' : 'THROUGH: a 5.1 … 7.2.4 input passes, fitted to the FORMAT (B-chain, delays and levels only)')).join('')}</div>
      <div class="cin-steers" aria-label="where the decoder steers">${steer}</div></div>
    <div class="wbs-mod-grp" data-title="FORMAT"><div class="cin-keys cin-fmt">${FORMATS.map((format) => key(`data-cin-format="${format}"`, format, state.format === format, `FORMAT ${format}: the room's loudspeakers (the outputs it lacks are silent; heights fold down, rears into the sides)`)).join('')}</div></div>
    <div class="wbs-mod-grp" data-title="SURROUND DELAY"><div class="cin-row">${dotName(`${state.surround_ms.toFixed(1)} MS`, 8)}${knob('surround_ms', state.surround_ms, 0, MAXIMUM_SURROUND_DELAY_MILLISECONDS, 0.5, 'DELAY', 'yellow')}</div></div>
    <div class="cin-noise-row">${stepHtml('PINK NOISE', 'noise')}<div class="cin-big" title="NOISE LEVEL ${state.noise_db.toFixed(1)} dBFS (drag up / down; double-click: −20)">${panelHtml({ id: MODULE_ID }, NOISE_PANEL, { noise_db: state.noise_db })}</div></div>
    <div class="wbs-mod-does">CINEMA PROCESSOR</div></section>`;
}

/** One output's column in its pair module: name, TRIM (user, 2026-12-18: "the levels here should be called Trims"), DELAY, the noise lamp, MUTE. */
function outHtml(outputName: string): string {
  const state = cinema.state, outputIndex = channelIndex(outputName);
  const noisy = state.noise.toUpperCase() === outputName;
  const on = plays(state.format, outputName);
  return `<div class="cin-out${on ? '' : ' cin-off'}" title="${escapeMarkup(on ? outputName : `${outputName}: not in ${state.format} (silent)`)}">
    ${dotName(outputName, 4, '', !on ? 'black' : state.mute[outputIndex] ? 'red' : 'green')}
    ${knob(`level_${outputIndex}`, state.level_db[outputIndex] ?? 0, -40, 12, 0.5, 'TRIM', 'white')}
    ${dotName(`${(state.level_db[outputIndex] ?? 0).toFixed(1)}`, 5)}
    ${knob(`delay_${outputIndex}`, state.delay_ms[outputIndex] ?? 0, 0, MAXIMUM_OUTPUT_DELAY_MILLISECONDS, 0.1, 'DELAY', 'yellow')}
    ${dotName(`${(state.delay_ms[outputIndex] ?? 0).toFixed(1)}`, 5)}
    <span class="cin-lamp${noisy ? ' lit' : ''}" title="PINK NOISE ${noisy ? 'on' : 'off'}">NOISE</span>
    ${key(`data-cin-mute="${outputIndex}"`, 'MUTE', !!state.mute[outputIndex], `MUTE ${outputName} (lit: muted)`, true)}</div>`;
}

/** One output module (one unit): a pair (or C alone), its micro POD-22 bars on top (meters in pairs), a column each. */
function pairHtml(pair: readonly string[]): string {
  const slots = pair.map((outputName) => `<div class="rc-tx-bar" data-meter-ch="${channelIndex(outputName)}"></div>`).join('');
  return `<section class="wbs-mod cin-mod cin-ch${idle()}" aria-label="M419 ${pair.join(' ')}">${top}
    <div class="rc-tx-bars cin-bars" data-cin-bars="${pair.join('-')}"><span class="rc-tx-pair">${slots}</span></div>
    <div class="cin-outs">${pair.map(outHtml).join('')}</div>
    <div class="wbs-mod-does">${pair.join(' ')}</div></section>`;
}

/**
 * A module another repository adds to the CINEMA view (the M419B B-Chain equaliser, through the shell's src/views/cinema-view.ts).
 * Why: a module repository may not import another; the shell hands each part to the view.
 */
export interface RackPart {
  /** Its modules' HTML (HyperText Markup Language), drawn after the M419's. */
  html(): string;
  /** Called after each draw. */
  drawn?(root: HTMLElement): void;
  /** A click (or Enter / Space) in the rack: true when it was the part's (the view then draws again). */
  click?(event: Event): boolean;
  /** A press in the rack: true when the part takes it (a fader drag). */
  press?(pointerEvent: PointerEvent): boolean;
  /** A wheel turn in the rack: true when it was the part's. */
  wheel?(wheelEvent: WheelEvent): boolean;
}

/** The CINEMA rack view. Why: the XTM (Ward-Beck XTM console) mounts one view for each rack. */
export class CinemaView {
  /** The held control: a range knob or a big knob is held, so the rack is not drawn under the hand. */
  private held = false;
  private last = new Map<string, number>();
  private pods = new Map<string, Pod22Rack8>();

  constructor(private element: HTMLElement, private parts: RackPart[] = []) {}

  /** Connects the view to the state and sets the handlers. */
  build(): this {
    installKnobDefs();
    cinema.onChange(() => this.render());
    racks.onChange(() => this.render()); // a flow that goes or returns: GONE, or its name again
    cinema.onLevels(() => this.levels());
    cinema.watch(this.element);
    racks.watch(this.element); // the input list needs the MXL (Media eXchange Layer) flows
    this.render();
    this.element.addEventListener('click', (event) => this.click(event));
    this.element.addEventListener('keydown', (keyboardEvent) => { if ((keyboardEvent.key === 'Enter' || keyboardEvent.key === ' ') && (keyboardEvent.target as HTMLElement).matches('[role="button"]')) this.click(keyboardEvent); });
    this.element.addEventListener('input', (event) => this.slide(event.target as HTMLElement, false));
    this.element.addEventListener('change', (event) => this.slide(event.target as HTMLElement, true));
    this.element.addEventListener('pointerdown', (pointerEvent) => this.press(pointerEvent));
    this.element.addEventListener('wheel', (wheelEvent) => this.wheel(wheelEvent), { passive: false });
    this.element.addEventListener('dblclick', (mouseEvent) => {
      const target = mouseEvent.target as HTMLElement;
      if (target.closest(`.ir-knob[data-ir-mod="${MODULE_ID}"]`)) { this.noiseTo(toT(NOISE_KNOB, -20), true); return; }
      const rangeInput = target.closest<HTMLInputElement>('input[data-cin-knob]');
      if (!rangeInput) return;
      rangeInput.value = rangeInput.dataset.cinKnob === 'surround_ms' ? '15' : '0';
      this.slide(rangeInput, true);
    });
    for (const eventName of ['pointerup', 'pointercancel'] as const) window.addEventListener(eventName, () => { if (this.held) { this.held = false; this.render(); } });
    return this;
  }

  /** Draws the rack again, except while a control is held or a list is open. */
  private render(): void {
    if (this.held || document.querySelector('.dm-menu, .dm-kbd')) return;
    this.element.innerHTML = `<div class="wbs-bay ir-bay cin-bay">${mainHtml()}${PAIRS.map(pairHtml).join('')}${this.parts.map((part) => part.html()).join('')}</div>`;
    const noiseStep = this.element.querySelector('.dm-step[data-step="noise"]');
    if (noiseStep) paintStep(noiseStep, noiseOptions(), cinema.state.noise.toUpperCase() === 'OFF' || cinema.state.noise === 'cycle' ? cinema.state.noise.toLowerCase() : cinema.state.noise.toUpperCase(), (value) => ({ 'cin-noise': value }), cinema.state.noise !== 'off');
    // Wide pairs for C also (its channel on both bars, as POD22 draws a channel alone): a bar alone has no scale.
    this.pods = new Map([...this.element.querySelectorAll<HTMLElement>('[data-cin-bars]')].map((barsElement) => [barsElement.dataset.cinBars!, new Pod22Rack8(barsElement, 2, true)]));
    this.parts.forEach((part) => part.drawn?.(this.element));
    this.levels();
  }

  /** Moves the input bar and the output meters (peaks of the last poll). */
  private levels(): void {
    const inputLevel = cinema.online && cinema.state.input.flow ? cinema.state.input.dbfs : -120;
    this.element.querySelector<HTMLElement>('[data-cin-bar="in"]')?.style.setProperty('--lvl', Math.max(0, Math.min(1, (inputLevel + 60) / 60)).toFixed(3));
    const outputLevels = CHANNELS.map((_, outputIndex) => cinema.state.output.dbfs[outputIndex] ?? -120);
    const meterLevels = cinema.online ? { peak: outputLevels, rms: outputLevels } : null;
    this.pods.forEach((pod) => pod.render(meterLevels));
    this.element.querySelectorAll<HTMLElement>('.cin-steer').forEach((lamp, steerIndex) => lamp.classList.toggle('lit', (cinema.state.steer[steerIndex] ?? 0) > 0.5));
  }

  /** Turns the big NOISE LEVEL knob to place `place` (0 … 1): its art, its title, the Tap (about 15 a second; always when `done`). */
  private noiseTo(place: number, done: boolean): void {
    const level = fromT(NOISE_KNOB, Math.max(0, Math.min(1, place)));
    const knobElement = this.element.querySelector<HTMLElement>(`.ir-knob[data-ir-mod="${MODULE_ID}"]`);
    knobElement?.querySelectorAll('.ir-rot').forEach((rotor) => rotor.setAttribute('transform', `rotate(${(-150 + 300 * toT(NOISE_KNOB, level)).toFixed(1)})`));
    if (knobElement) { knobElement.title = `NOISE LEVEL ${level.toFixed(1)} dBFS`; knobElement.setAttribute('aria-valuenow', String(level)); }
    cinema.state.noise_db = level;
    const now = performance.now();
    if (!done && now - (this.last.get('noise_db') ?? 0) < 66) return;
    this.last.set('noise_db', now);
    cinema.set({ noise_db: level });
    if (done) this.render();
  }

  /** A press: the big knob turns by the drag law; a part may take it (the M419B's faders). */
  private press(pointerEvent: PointerEvent): void {
    const target = pointerEvent.target as HTMLElement;
    if (target.closest('input[type=range]')) { this.held = true; return; }
    if (!cinema.online) return;
    if (target.closest(`.ir-knob[data-ir-mod="${MODULE_ID}"]`)) {
      this.held = true;
      knobDragTravel(pointerEvent, target.closest(`.ir-knob[data-ir-mod="${MODULE_ID}"]`)!, NOISE_KNOB, toT(NOISE_KNOB, cinema.state.noise_db), (place) => this.noiseTo(place, false), () => { this.held = false; this.noiseTo(toT(NOISE_KNOB, cinema.state.noise_db), true); });
      return;
    }
    for (const part of this.parts) if (part.press?.(pointerEvent)) { this.held = true; return; }
  }

  /** A wheel turn: the big knob (1 % a notch), or a part's. */
  private wheel(wheelEvent: WheelEvent): void {
    if (!cinema.online) return;
    if ((wheelEvent.target as HTMLElement).closest(`.ir-knob[data-ir-mod="${MODULE_ID}"]`)) {
      wheelEvent.preventDefault();
      const delta = wheelTravel(wheelEvent, NOISE_KNOB);
      if (delta) this.noiseTo(toT(NOISE_KNOB, cinema.state.noise_db) + delta, true);
      return;
    }
    for (const part of this.parts) if (part.wheel?.(wheelEvent)) return;
  }

  /** A range knob moved: turns it at once and sends about 15 times a second (always on release). */
  private slide(target: HTMLElement, done: boolean): void {
    const rangeInput = target.closest<HTMLInputElement>('input[data-cin-knob]');
    if (!rangeInput) return;
    const value = +rangeInput.value, knobKey = rangeInput.dataset.cinKnob!;
    rangeInput.closest<HTMLElement>('.wr-pan')?.style.setProperty('--rot', `${knobAngle(value, +rangeInput.min, +rangeInput.max)}deg`);
    const now = performance.now();
    if (!done && now - (this.last.get(knobKey) ?? 0) < 66) return;
    this.last.set(knobKey, now);
    const out = /^(level|delay)_(\d+)$/.exec(knobKey);
    if (out) {
      const outputIndex = +out[2]!, field = out[1] === 'level' ? 'level_db' : 'delay_ms';
      cinema.state[field][outputIndex] = value;
      cinema.set({ [field]: { [CHANNELS[outputIndex]!]: value } });
    } else {
      (cinema.state as unknown as Record<string, number>)[knobKey] = value;
      cinema.set({ [knobKey]: value });
    }
    if (done) this.render();
  }

  /** Handles a click (or Enter / Space). */
  private click(event: Event): void {
    if (!cinema.online) return;
    if (stepScreenClick(event, () => noiseOptions(), (_group, value) => ({ 'cin-noise': value }))) return;
    for (const part of this.parts) if (part.click?.(event)) { this.render(); return; }
    const target = event.target as HTMLElement;
    const at = (selector: string) => target.closest<HTMLElement>(selector);
    const mode = at('[data-cin-mode]');
    if (mode) { cinema.state.mode = mode.dataset.cinMode as 'steered'; cinema.set({ mode: cinema.state.mode }); this.render(); return; }
    const formatKey = at('[data-cin-format]');
    if (formatKey) { cinema.state.format = formatKey.dataset.cinFormat as '5.1'; cinema.set({ format: cinema.state.format }); this.render(); return; }
    const noiseKey = at('[data-cin-noise]');
    if (noiseKey) { cinema.state.noise = noiseKey.dataset.cinNoise!; cinema.set({ noise: cinema.state.noise }); this.render(); return; }
    const muteKey = at('[data-cin-mute]');
    if (muteKey) { const outputIndex = +muteKey.dataset.cinMute!; cinema.state.mute[outputIndex] = !cinema.state.mute[outputIndex]; cinema.set({ mute: { [CHANNELS[outputIndex]!]: cinema.state.mute[outputIndex] } }); this.render(); return; }
    const inputScreen = at('[data-cin-in]');
    if (inputScreen) {
      event.preventDefault();
      if (dotMenuOpenFrom(inputScreen)) { closeDotMenu(); return; }
      // no output of the processor in its own list: that would be a loop
      const choices: DotChoice[] = [{ value: '', label: 'NONE' }, ...racks.flows
        .filter((flow) => flow.id !== 'wbs-cinema-out' && flow.rate === 48000)
        .map((flow) => ({ value: flow.id, label: `${flow.label || flow.id} (${flow.channels})`, title: flow.id }))];
      openDotMenu(inputScreen, heldPick('cinema', choices, cinema.state.input.flow, cinema.state.input.label), cinema.state.input.flow, (flowId) => cinema.set({ flow: flowId }), undefined, 'M419 input');
    }
  }
}

export { cinema, CHANNELS, BANDS, plays } from './cinema';
