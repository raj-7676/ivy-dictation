import React from 'react';
import { HardwareMode } from '../types';
import { HoneyTabs } from './HoneyControls';

// What each mode does in practice, in plain words: the picker in the setup wizard and in Settings, and the
// confirmation before switching. Times are for Ivy's own model.

const COMBOS: Record<HardwareMode, { title: string; when: string; points: string[] }> = {
  gpu: {
    title: 'GPU',
    when: 'Best if you have a graphics card',
    points: ['A 1-minute dictation is ready in about 2 seconds.', 'Moves to the CPU by itself on battery and while a game needs the card.'],
  },
  cpu: {
    title: 'CPU',
    when: 'Works on any PC',
    points: ['A 1-minute dictation takes about 10 to 20 seconds.', 'Uses no graphics memory. Same words, just slower.'],
  },
};

export const modeCombo = (mode: HardwareMode) => COMBOS[mode];

export const ModeMatrix: React.FC<{ hardwareMode: HardwareMode; onPick: (mode: HardwareMode) => void; gpuOff?: string }> = ({ hardwareMode, onPick, gpuOff }) => (
  <HoneyTabs
    label="Where Ivy runs"
    value={hardwareMode}
    onPick={onPick}
    round={18}
    className="w-full gap-3"
    itemClass="flex-1 min-w-0 px-6 py-5 rounded-[18px] flex flex-col text-left bg-white/[0.05] !whitespace-normal"
    items={(['gpu', 'cpu'] as HardwareMode[]).map((id) => ({
      id,
      disabled: id === 'gpu' && !!gpuOff,
      title: id === 'gpu' ? gpuOff : undefined,
      label: (
        <>
          <span className="block text-[18px] font-semibold">{COMBOS[id].title}</span>
          <span className="block text-[14px] font-medium">{COMBOS[id].when}</span>
          {COMBOS[id].points.map((p) => (
            <span key={p} className="block text-[13px] leading-snug mt-2.5">
              {p}
            </span>
          ))}
        </>
      ),
    }))}
  />
);
