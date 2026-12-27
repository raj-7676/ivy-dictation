import React, { useState } from 'react';
import { HoneyButton } from './HoneyControls';
import { X } from 'lucide-react';
import { SettingsConfig } from '../types';

interface DictionaryViewProps {
  settings: SettingsConfig;
  onUpdateSettings: (newSettings: Partial<SettingsConfig>) => void;
}

export const DictionaryView: React.FC<DictionaryViewProps> = ({ settings, onUpdateSettings }) => {
  const [newWord, setNewWord] = useState('');

  const addWord = (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = newWord.trim();
    if (!trimmed) return void document.getElementById('dictionary-input')?.focus();
    // The same word again, in other capitals, is a new spelling of it.
    const others = settings.personalDictionary.filter((w) => w.toLowerCase() !== trimmed.toLowerCase());
    onUpdateSettings({ personalDictionary: [...others, trimmed] });
    setNewWord('');
  };

  const [trigger, setTrigger] = useState('');
  const [snippetText, setSnippetText] = useState('');
  const snippets = settings.snippets ?? [];
  const addSnippet = (e: React.FormEvent) => {
    e.preventDefault();
    const t = trigger.trim();
    const body = snippetText.trim();
    if (!t || !body) return void document.getElementById(t ? 'snippet-text' : 'snippet-trigger')?.focus();
    const others = snippets.filter((s) => s.trigger.toLowerCase() !== t.toLowerCase());
    onUpdateSettings({ snippets: [...others, { trigger: t, text: body }] });
    setTrigger('');
    setSnippetText('');
  };

  const removeWord = (word: string) => {
    onUpdateSettings({
      personalDictionary: settings.personalDictionary.filter((w) => w !== word),
    });
  };

  return (
    <div id="screen-dictionary" className="flex-1 flex flex-col h-full overflow-y-auto">
      <div className="px-8 pt-7 pb-10 w-full space-y-7">
        <div>
          <h1 className="text-[28px] font-semibold tracking-tight text-white/95">Dictionary</h1>
          <p className="text-[16px] leading-snug text-white/80 mt-2 text-pretty max-w-2xl">
            Names, jargon and spellings Ivy keeps getting wrong. Teach each one once and it stops
            guessing.
          </p>
        </div>

        <form onSubmit={addWord} className="flex gap-2 max-w-xl">
          <input
            id="dictionary-input"
            type="text"
            value={newWord}
            onChange={(e) => setNewWord(e.target.value)}
            maxLength={100}
            placeholder="Add a word or phrase"
            aria-label="Word or phrase"
            className="flex-1 w-full rounded-xl bg-white/[0.06] text-white placeholder:text-white/50 outline-none focus:bg-white/[0.09] transition-colors duration-150 px-4 py-3 text-[14px]"
          />
          <HoneyButton
            id="dictionary-add-btn"
            type="submit"
            className="!h-11">
            Add
          </HoneyButton>
        </form>

        {settings.personalDictionary.length === 0 ? (
          <p className="text-[13px] text-white/55">Nothing taught yet.</p>
        ) : (
          <div>
            <div className="text-[12px] text-white/55 mb-3">
              {settings.personalDictionary.length} term
              {settings.personalDictionary.length === 1 ? '' : 's'}
            </div>
            <div className="flex flex-wrap gap-2">
              {settings.personalDictionary.map((word) => (
                <span
                  key={word}
                  className="inline-flex items-center gap-2 max-w-full pl-3.5 pr-2 py-1.5 rounded-full text-[12px] text-white/85"
                  style={{
                    backgroundColor: 'rgba(255,255,255,0.08)',
                  }}
                >
                  <span className="truncate" title={word}>{word}</span>
                  <button
                    onClick={() => removeWord(word)}
                    className="text-white/55 hover:text-red-400 transition-colors duration-150"
                    title={`Remove ${word}`}
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                </span>
              ))}
            </div>
          </div>
        )}

        <div className="pt-6 space-y-4">
          <div>
            <h2 className="text-[17px] font-semibold tracking-tight text-white/90">Snippets</h2>
            <p className="text-[16px] leading-snug text-white/80 mt-2 text-pretty max-w-2xl">
              Say a trigger phrase anywhere in a sentence, and Ivy types the full text you saved in its place.
              "Send it to my email address" becomes "Send it to you@example.com".
            </p>
            <p className="text-[12px] text-white/55 mt-1 leading-relaxed max-w-xl">
              Pick a phrase you'd never say by accident. Ctrl + Z undoes a paste if one slips through.
            </p>
          </div>
          <form onSubmit={addSnippet} className="flex flex-col gap-2 max-w-xl">
            <input
              id="snippet-trigger"
              type="text"
              value={trigger}
              maxLength={80}
              onChange={(e) => setTrigger(e.target.value)}
              placeholder='When I say… (e.g. "my email address")'
              aria-label="When I say"
              className="w-full rounded-xl bg-white/[0.06] text-white placeholder:text-white/50 outline-none focus:bg-white/[0.09] transition-colors duration-150 px-4 py-3 text-[14px]"
            />
            <textarea
              id="snippet-text"
              value={snippetText}
              maxLength={5000}
              rows={3}
              onChange={(e) => setSnippetText(e.target.value)}
              placeholder="…type this (e.g. you@example.com)"
              aria-label="Type this"
              className="w-full rounded-xl bg-white/[0.06] text-white placeholder:text-white/50 outline-none focus:bg-white/[0.09] transition-colors duration-150 px-4 py-3 text-[14px] resize-none"
            />
            <HoneyButton type="submit"
              className="self-start">
              Save snippet
            </HoneyButton>
          </form>
          {snippets.length > 0 && (
            <div className="flex flex-col gap-2">
              {snippets.map((s) => (
                <div
                  key={s.trigger}
                  className="flex items-start justify-between gap-3 px-3.5 py-2.5 rounded-xl"
                  style={{ backgroundColor: 'rgba(255,255,255,0.04)' }}
                >
                  <div className="min-w-0">
                    <div className="text-[13px] font-medium text-white/90 break-words">"{s.trigger}"</div>
                    <div className="text-[12px] text-white/65 whitespace-pre-wrap break-words">{s.text}</div>
                  </div>
                  <button
                    onClick={() => onUpdateSettings({ snippets: snippets.filter((x) => x.trigger !== s.trigger) })}
                    className="text-white/55 hover:text-red-400 transition-colors shrink-0 mt-0.5"
                    title={`Remove "${s.trigger}"`}
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
