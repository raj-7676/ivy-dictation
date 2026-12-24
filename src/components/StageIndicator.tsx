import React from 'react';
import { HoneyTabs } from './HoneyControls';

export type OnboardingStage = 1 | 2 | 3 | 4 | 5 | 6 | 7;

const STEPS = ['Shortcut', 'No text box', 'GPU or CPU', 'Tone', 'Voice test', 'Self-correction', 'Privacy'];

/** Where you are in the setup: the honey flows from step to step. Steps not reached yet can't be opened. */
export const StageIndicator: React.FC<{
  currentStage: OnboardingStage;
  completedStages: Set<OnboardingStage>;
  onSelectStage: (stage: OnboardingStage) => void;
}> = ({ currentStage, completedStages, onSelectStage }) => (
  <HoneyTabs
    label="Setup steps"
    value={currentStage}
    onPick={onSelectStage}
    itemClass="h-9 px-4 rounded-full text-[13px] font-medium"
    items={STEPS.map((label, i) => {
      const id = (i + 1) as OnboardingStage;
      return { id, label, disabled: id !== currentStage && !completedStages.has(id), elementId: `stage-indicator-btn-${id}` };
    })}
  />
);
