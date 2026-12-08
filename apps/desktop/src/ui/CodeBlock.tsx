import { useEffect, useRef, useState } from 'react';
import { cx } from './cx.ts';
import { IconButton } from './IconButton.tsx';

export type CodeBlockProps = {
  code: string;
  label?: string;
  maxHeight?: number | string;
  className?: string;
  onCopy?: (code: string) => void;
};

export function useCopyFeedback(onCopy?: (value: string) => void): { copied: boolean; copy: (value: string) => void } {
  const [copied, setCopied] = useState(false);
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const mountedRef = useRef(true);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      if (timerRef.current !== null) clearTimeout(timerRef.current);
    };
  }, []);

  const markCopied = () => {
    if (!mountedRef.current) return;
    setCopied(true);
    if (timerRef.current !== null) clearTimeout(timerRef.current);
    timerRef.current = setTimeout(() => {
      setCopied(false);
      timerRef.current = null;
    }, 1500);
  };

  const copy = (value: string) => {
    if (onCopy) {
      onCopy(value);
      markCopied();
      return;
    }
    if (typeof navigator !== 'undefined' && navigator.clipboard) {
      void navigator.clipboard.writeText(value).then(
        () => markCopied(),
        () => {},
      );
    }
  };

  return { copied, copy };
}

export function CodeBlock({ code, label = '原文', maxHeight, className, onCopy }: CodeBlockProps) {
  const { copied, copy } = useCopyFeedback(onCopy);

  return (
    <div className={cx('du-codeblock', className)}>
      <div className="du-codeblock-h">
        <span>{label}</span>
        <IconButton
          icon={copied ? 'check' : 'copy'}
          label={copied ? '已复制' : '复制'}
          size="sm"
          onClick={() => copy(code)}
        />
      </div>
      <pre style={maxHeight !== undefined ? { maxHeight } : undefined}>
        <code>{code}</code>
      </pre>
    </div>
  );
}
