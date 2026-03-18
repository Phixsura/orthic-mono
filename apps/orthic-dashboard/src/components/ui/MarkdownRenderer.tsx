import { memo, useState, useCallback, isValidElement, Children } from 'react';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import rehypeHighlight from 'rehype-highlight';
import 'highlight.js/styles/github-dark.min.css';
import { Copy, Check } from 'lucide-react';
import { cn } from '@/lib/utils';

interface MarkdownRendererProps {
  content: string;
  className?: string;
  isStreaming?: boolean;
}

/** Recursively extract plain text from React children (handles highlight.js spans) */
function extractText(node: React.ReactNode): string {
  if (typeof node === 'string') return node;
  if (typeof node === 'number') return String(node);
  if (!node) return '';
  if (Array.isArray(node)) return node.map(extractText).join('');
  if (isValidElement(node)) return extractText(node.props.children);
  return '';
}

function CodeBlockWrapper({ children, language }: { children: React.ReactNode; language: string }) {
  const [copied, setCopied] = useState(false);
  const codeText = extractText(children).replace(/\n$/, '');

  const handleCopy = useCallback(async () => {
    await navigator.clipboard.writeText(codeText);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  }, [codeText]);

  return (
    <div className="relative my-3 rounded-lg overflow-hidden border border-slate-700 bg-[#0d1117]">
      {/* Header bar */}
      <div className="flex items-center justify-between px-4 py-2 bg-[#161b22] border-b border-slate-700/50">
        <span className="text-xs font-mono text-slate-400">{language || 'code'}</span>
        <button
          onClick={handleCopy}
          className={cn(
            'flex items-center gap-1.5 text-xs transition-colors',
            copied ? 'text-emerald-400' : 'text-slate-400 hover:text-slate-200'
          )}
        >
          {copied ? (
            <><Check className="h-3.5 w-3.5" /><span>Copied</span></>
          ) : (
            <><Copy className="h-3.5 w-3.5" /><span>Copy</span></>
          )}
        </button>
      </div>
      {/* Code content — pass through rehype-highlight spans for syntax coloring */}
      <div className="overflow-x-auto p-4 text-[13px] leading-relaxed">
        <pre className="!m-0 !p-0 !bg-transparent">
          <code className="!p-0 !bg-transparent">{children}</code>
        </pre>
      </div>
    </div>
  );
}

export const MarkdownRenderer = memo(function MarkdownRenderer({
  content,
  className,
  isStreaming,
}: MarkdownRendererProps) {
  return (
    <div
      className={cn(
        'markdown-body prose prose-slate max-w-none',
        // Typography
        'prose-p:my-2 prose-p:leading-7',
        'prose-headings:font-semibold prose-headings:text-slate-900',
        'prose-h1:text-xl prose-h2:text-lg prose-h3:text-base',
        'prose-h1:mt-6 prose-h1:mb-3 prose-h2:mt-5 prose-h2:mb-2 prose-h3:mt-4 prose-h3:mb-2',
        // Lists
        'prose-ul:my-2 prose-ol:my-2 prose-li:my-0.5',
        'prose-ul:pl-5 prose-ol:pl-5',
        // Links
        'prose-a:text-indigo-600 prose-a:no-underline hover:prose-a:underline',
        // Blockquotes
        'prose-blockquote:border-l-indigo-400 prose-blockquote:bg-slate-50 prose-blockquote:py-1 prose-blockquote:px-4 prose-blockquote:rounded-r-lg prose-blockquote:not-italic',
        // Tables
        'prose-table:border-collapse prose-th:bg-slate-50 prose-th:border-slate-200 prose-td:border-slate-200',
        // Strong/em
        'prose-strong:text-slate-900 prose-em:text-slate-700',
        // HR
        'prose-hr:border-slate-200',
        className
      )}
    >
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        rehypePlugins={[rehypeHighlight]}
        children={content}
        components={{
          // Fenced code blocks: <pre><code class="language-xxx hljs">...highlighted spans...</code></pre>
          // We wrap in our styled CodeBlockWrapper, passing through the highlighted children
          pre({ children }) {
            const child = Children.toArray(children)[0];
            if (isValidElement(child)) {
              const props = child.props as { className?: string; children?: React.ReactNode };
              const codeClassName: string = props.className || '';
              const match = /language-(\w+)/.exec(codeClassName);
              const language = match ? match[1] : '';
              // Pass through children WITH rehype-highlight spans intact for syntax coloring
              return (
                <CodeBlockWrapper language={language}>
                  {props.children}
                </CodeBlockWrapper>
              );
            }
            return (
              <div className="overflow-x-auto my-3 rounded-lg bg-[#0d1117] p-4 text-[13px] text-slate-200 font-mono">
                <pre className="!m-0 !p-0 !bg-transparent">{children}</pre>
              </div>
            );
          },
          // Inline code only — NOT called for code inside <pre> since pre intercepts first
          // react-markdown calls code() for both inline and block, but since we handle
          // the <pre> wrapper ourselves above, code() is only hit for inline `backtick` code
          code({ children, className }) {
            // If this has a language class, it's a block code inside pre — should not happen
            // since pre is handled above, but guard anyway
            if (className && /language-/.test(className)) {
              return <code className={className}>{children}</code>;
            }
            return (
              <code className="px-1.5 py-0.5 rounded-md bg-slate-100 border border-slate-200 text-[13px] font-mono text-indigo-700 not-prose">
                {children}
              </code>
            );
          },
          // Links open in new tab
          a({ href, children, ...props }) {
            return (
              <a href={href} target="_blank" rel="noopener noreferrer" {...props}>
                {children}
              </a>
            );
          },
          // Better table styling
          table({ children }) {
            return (
              <div className="overflow-x-auto my-3 rounded-lg border border-slate-200">
                <table className="min-w-full">{children}</table>
              </div>
            );
          },
        }}
      />
      {isStreaming && (
        <span className="inline-block w-[2px] h-5 bg-indigo-500 ml-0.5 align-text-bottom animate-cursor-blink" />
      )}
    </div>
  );
});
