import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { ProjectsMgrTransport } from '../../transport/types';
import type { StepsDocReadDto } from '../../types/steps';
import { renderMarkdownSafe, resolveRelativeDocPath } from './markdown';
import { IconArrowLeft, IconBook, IconClose, IconCode, IconToc } from './StepsIcons';

interface DocReaderProps {
  repoPath: string;
  relPath: string;
  transport: ProjectsMgrTransport;
  refreshNonce: number;
  backLabel?: string;
  embedded?: boolean;
  onClose: () => void;
  onNavigateDoc?: (nextRelPath: string) => void;
  onOpenInFiles?: (relPath: string, openInSplit: boolean) => void;
}

function formatBytes(size: number): string {
  if (size < 1024) return `${size} B`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`;
  return `${(size / (1024 * 1024)).toFixed(2)} MB`;
}

export const DocReader: React.FC<DocReaderProps> = ({
  repoPath,
  relPath,
  transport,
  refreshNonce,
  backLabel = '返回',
  embedded = false,
  onClose,
  onNavigateDoc,
  onOpenInFiles,
}) => {
  const [history, setHistory] = useState<string[]>([]);
  const [activePath, setActivePath] = useState<string>(relPath);
  const [doc, setDoc] = useState<StepsDocReadDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [mode, setMode] = useState<'preview' | 'source'>('preview');
  const [tocOpen, setTocOpen] = useState(false);

  const bodyRef = useRef<HTMLDivElement | null>(null);
  const scrollRef = useRef<HTMLDivElement | null>(null);

  // 外部选中新文档时同步路径并清空内部跳转栈
  useEffect(() => {
    setActivePath(relPath);
    setHistory([]);
    setMode('preview');
  }, [relPath, repoPath]);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    void transport
      .stepsReadDoc({ repoPath, relPath: activePath })
      .then((res) => {
        if (cancelled) return;
        setDoc(res);
        setLoading(false);
      })
      .catch((err) => {
        if (cancelled) return;
        setError(err instanceof Error ? err.message : String(err));
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [activePath, refreshNonce, repoPath, transport]);

  const rendered = useMemo(() => {
    if (!doc || mode !== 'preview') return null;
    return renderMarkdownSafe(doc.body);
  }, [doc, mode]);

  // 异步安全加载文档内引用的本地相对图片
  useEffect(() => {
    if (!doc || !rendered || rendered.localImages.length === 0) return;
    let cancelled = false;
    const container = bodyRef.current;
    if (!container) return;

    for (const href of rendered.localImages) {
      void transport
        .stepsReadLocalAsset({
          repoPath,
          baseRelPath: doc.relPath,
          assetHref: href,
        })
        .then((dataUrl) => {
          if (cancelled || !container) return;
          const imgs = container.querySelectorAll<HTMLImageElement>('img[data-local-img]');
          imgs.forEach((img) => {
            if (img.getAttribute('data-local-img') !== href) return;
            img.classList.remove('md-img-loading');
            if (dataUrl) {
              img.src = dataUrl;
            } else {
              img.classList.add('md-img-missing');
            }
          });
        })
        .catch(() => {
          if (cancelled || !container) return;
          const imgs = container.querySelectorAll<HTMLImageElement>('img[data-local-img]');
          imgs.forEach((img) => {
            if (img.getAttribute('data-local-img') === href) {
              img.classList.remove('md-img-loading');
              img.classList.add('md-img-missing');
            }
          });
        });
    }

    return () => {
      cancelled = true;
    };
  }, [doc, rendered, repoPath, transport]);

  const scrollToHeading = useCallback((slug: string) => {
    const container = bodyRef.current;
    if (!container) return;
    const target = container.querySelector<HTMLElement>(`[id="${CSS.escape(slug)}"]`);
    if (target) {
      target.scrollIntoView({ behavior: 'smooth', block: 'start' });
    }
  }, []);

  const handleBodyClick = useCallback(
    (e: React.MouseEvent<HTMLDivElement>) => {
      const target = e.target as HTMLElement | null;
      if (!target) return;

      // 1. 代码块复制按钮
      const copyBtn = target.closest<HTMLButtonElement>('.md-code-copy');
      if (copyBtn && rendered) {
        const idx = Number(copyBtn.dataset.copyIdx);
        const code = rendered.codeBlocks[idx];
        if (typeof code === 'string' && navigator.clipboard) {
          void navigator.clipboard.writeText(code).then(() => {
            copyBtn.textContent = '已复制';
            window.setTimeout(() => {
              copyBtn.textContent = '复制';
            }, 1400);
          });
        }
        return;
      }

      // 2. 文内标题锚点
      const anchor = target.closest<HTMLAnchorElement>('a.md-anchor-link');
      if (anchor) {
        e.preventDefault();
        const rawSlug = decodeURIComponent((anchor.getAttribute('href') || '').replace(/^#/, ''));
        if (rawSlug) scrollToHeading(rawSlug);
        return;
      }

      // 3. 相对链接导航（.md 留在阅读器内，源码文件一键跳至文件专题）
      const localLink = target.closest<HTMLAnchorElement>('a.md-local-link');
      if (localLink && doc) {
        e.preventDefault();
        const href = localLink.getAttribute('data-local-href') || '';
        if (!href) return;
        const nextRel = resolveRelativeDocPath(doc.relPath, href);
        if (nextRel && nextRel.toLowerCase().endsWith('.md')) {
          setHistory((prev) => [...prev, activePath]);
          setActivePath(nextRel);
          onNavigateDoc?.(nextRel);
          if (scrollRef.current) scrollRef.current.scrollTop = 0;
        } else if (nextRel && onOpenInFiles) {
          onOpenInFiles(nextRel, e.shiftKey);
        }
      }
    },
    [activePath, doc, onNavigateDoc, onOpenInFiles, rendered, scrollToHeading],
  );

  const handleBack = () => {
    if (history.length > 0) {
      const prev = history[history.length - 1];
      setHistory((list) => list.slice(0, -1));
      setActivePath(prev);
      if (scrollRef.current) scrollRef.current.scrollTop = 0;
    } else {
      onClose();
    }
  };

  return (
    <div className={`doc-reader ${embedded ? 'is-embedded' : ''}`}>
      <div className="reader-toolbar">
        <div className="reader-left">
          {(!embedded || history.length > 0) && (
            <button
              type="button"
              className="reader-back-btn"
              onClick={handleBack}
              title={history.length > 0 ? '返回上一篇文档' : backLabel}
            >
              <IconArrowLeft size={14} />
              <span>{history.length > 0 ? '上一篇' : backLabel}</span>
            </button>
          )}
          <div className="reader-title-block" title={doc?.relPath ?? activePath}>
            <span className="reader-filename">{doc?.name ?? activePath.split('/').pop()}</span>
            <span className="reader-relpath">{doc?.relPath ?? activePath}</span>
          </div>
        </div>

        <div className="reader-actions">
          {doc && onOpenInFiles && (
            <button
              type="button"
              className="reader-tool-btn"
              onClick={(e) => onOpenInFiles(doc.relPath, e.shiftKey)}
              title="在文件专题中打开或编辑此文档（Shift+点击在右侧分屏打开）"
            >
              <span>文件编辑</span>
            </button>
          )}
          {doc && <span className="reader-size-pill">{formatBytes(doc.size)}</span>}
          {doc && doc.toc.length > 0 && mode === 'preview' && (
            <button
              type="button"
              className={`reader-tool-btn ${tocOpen ? 'is-active' : ''}`}
              onClick={() => setTocOpen((v) => !v)}
              title="切换目录大纲"
            >
              <IconToc size={13} />
              <span>目录 ({doc.toc.length})</span>
            </button>
          )}
          <div className="reader-mode-group">
            <button
              type="button"
              className={`reader-mode-btn ${mode === 'preview' ? 'is-active' : ''}`}
              onClick={() => setMode('preview')}
              title="Markdown 渲染预览"
            >
              <IconBook size={12} />
              <span>预览</span>
            </button>
            <button
              type="button"
              className={`reader-mode-btn ${mode === 'source' ? 'is-active' : ''}`}
              onClick={() => setMode('source')}
              title="查看只读原始 Markdown"
            >
              <IconCode size={12} />
              <span>源码</span>
            </button>
          </div>
          {!embedded && (
            <button
              type="button"
              className="reader-icon-btn"
              onClick={onClose}
              title="关闭阅读器"
              aria-label="关闭阅读器"
            >
              <IconClose size={14} />
            </button>
          )}
        </div>
      </div>

      {doc?.truncated && (
        <div className="reader-warn-banner">
          文档超过 512 KB，为保持流畅已仅加载前 512 KB 只读预览。
        </div>
      )}

      <div className="reader-body-shell">
        {tocOpen && doc && doc.toc.length > 0 && mode === 'preview' && (
          <aside className="reader-toc-panel">
            <div className="reader-toc-title">文档目录</div>
            <div className="reader-toc-list">
              {doc.toc.map((h) => (
                <button
                  key={`${h.slug}-${h.depth}`}
                  type="button"
                  className={`reader-toc-item depth-${h.depth}`}
                  onClick={() => scrollToHeading(h.slug)}
                  title={h.text}
                >
                  {h.text}
                </button>
              ))}
            </div>
          </aside>
        )}

        <div className="reader-scroll" ref={scrollRef}>
          {loading ? (
            <div className="steps-muted-box">正在加载文档...</div>
          ) : error ? (
            <div className="steps-error-box">无法读取文档：{error}</div>
          ) : doc && mode === 'source' ? (
            <pre className="reader-source">{doc.raw}</pre>
          ) : doc && rendered ? (
            <article
              ref={bodyRef}
              className="md-body"
              onClick={handleBodyClick}
              dangerouslySetInnerHTML={{ __html: rendered.html }}
            />
          ) : null}
        </div>
      </div>
    </div>
  );
};
