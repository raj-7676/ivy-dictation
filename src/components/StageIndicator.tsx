import React from 'react';
import { HoneyTabs } from './HoneyControls';

export type OnboardingStage = 1 | 2 | 3 | 4 | 5 | 6 | 7;

const STEPS = ['Shortcut', 'No text box', 'Tone', 'Privacy', 'Voice test', 'Self-correction', 'Performance'];

/** Where you are in the setup: the honey flows from step to step. Every step can be opened at any time, as with Next. */
export const StageIndicator: React.FC<{
  currentStage: OnboardingStage;
  onSelectStage: (stage: OnboardingStage) => void;
}> = ({ currentStage, onSelectStage }) => (
  <HoneyTabs
    label="Setup steps"
    value={currentStage}
    onPick={onSelectStage}
    itemClass="h-9 px-4 max-sm:px-2 rounded-full text-[13px] font-medium"
    items={STEPS.map((label, i) => {
      const id = (i + 1) as OnboardingStage;
      return { id, label, elementId: `stage-indicator-btn-${id}` };
    })}
  />
);
