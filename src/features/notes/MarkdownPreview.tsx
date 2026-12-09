import ReactMarkdown from "react-markdown";

interface MarkdownPreviewProps {
  markdown: string;
}

/**
 * Renders Markdown safely using `react-markdown` without raw HTML (`rehype-raw` is never enabled).
 */
export function MarkdownPreview({ markdown }: MarkdownPreviewProps) {
  if (markdown.trim().length === 0) {
    return (
      <p className="text-xs italic text-[var(--text-secondary)]">
        Nothing to preview yet.
      </p>
    );
  }

  return (
    <div className="min-w-0 space-y-3 break-words text-sm leading-relaxed text-[var(--text-primary)]">
      <ReactMarkdown
        components={{
          h1: ({ children }) => (
            <h1 className="text-xl font-semibold tracking-tight">{children}</h1>
          ),
          h2: ({ children }) => (
            <h2 className="text-lg font-semibold tracking-tight">{children}</h2>
          ),
          h3: ({ children }) => (
            <h3 className="text-base font-semibold">{children}</h3>
          ),
          p: ({ children }) => <p className="leading-relaxed">{children}</p>,
          ul: ({ children }) => <ul className="list-disc space-y-1 pl-5">{children}</ul>,
          ol: ({ children }) => <ol className="list-decimal space-y-1 pl-5">{children}</ol>,
          blockquote: ({ children }) => (
            <blockquote className="border-l-2 border-[var(--accent)] pl-3 italic text-[var(--text-secondary)]">
              {children}
            </blockquote>
          ),
          a: ({ href, children }) => (
            <a
              href={href}
              target="_blank"
              rel="noreferrer noopener"
              className="text-[var(--accent)] underline underline-offset-2"
            >
              {children}
            </a>
          ),
          pre: ({ children }) => (
            <pre className="max-w-full overflow-x-auto rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-muted)] p-3 text-xs">
              {children}
            </pre>
          ),
          code: ({ className, children }) => {
            const isBlock = Boolean(className);
            return isBlock ? (
              <code className="font-mono text-xs">{children}</code>
            ) : (
              <code className="rounded bg-[var(--bg-muted)] px-1 py-0.5 font-mono text-xs">
                {children}
              </code>
            );
          },
        }}
      >
        {markdown}
      </ReactMarkdown>
    </div>
  );
}
