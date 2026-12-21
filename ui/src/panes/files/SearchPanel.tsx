import React, { useEffect, useRef, useState } from 'react';
import type { ProjectsMgrTransport } from '../../transport/types';
import type { FilesContentSearchDto } from '../../types/files';
import { IconChevronDown, IconChevronRight, IconSearch } from './FilesIcons';

interface SearchPanelProps {
  repoPath: string;
  transport: ProjectsMgrTransport;
  focusNonce: number;
  onOpenMatch: (relPath: string, lineNumber: number, openInSplit?: boolean) => void;
}

export const SearchPanel: React.FC<SearchPanelProps> = ({
  repoPath,
  transport,
  focusNonce,
  onOpenMatch,
}) => {
  const [query, setQuery] = useState('');
  const [caseSensitive, setCaseSensitive] = useState(false);
  const [useRegex, setUseRegex] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<FilesContentSearchDto | null>(null);
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());

  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (focusNonce > 0) {
      window.setTimeout(() => inputRef.current?.focus(), 20);
    }
  }, [focusNonce]);

  // 切换项目时重置搜索结果
  useEffect(() => {
    setResult(null);
    setError(null);
    setCollapsed(new Set());
  }, [repoPath]);

  const runSearch = async () => {
    const q = query.trim();
    if (!q) {
      setResult(null);
      setError(null);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const res = await transport.filesContentSearch({
        repoPath,
        query: q,
        caseSensitive,
        useRegex,
        maxMatches: 500,
      });
      setResult(res);
      setCollapsed(new Set());
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      setResult(null);
    } finally {
      setLoading(false);
    }
  };

  const toggleFile = (relPath: string) => {
    setCollapsed((prev) => {
      const next = new Set(prev);
      if (next.has(relPath)) next.delete(relPath);
      else next.add(relPath);
      return next;
    });
  };

  return (
    <div className="fsp-root">
      <form
        className="fsp-form"
        onSubmit={(e) => {
          e.preventDefault();
          void runSearch();
        }}
      >
        <div className="fsp-input-row">
          <IconSearch size={13} className="fsp-icon" />
          <input
            ref={inputRef}
            type="text"
            className="fsp-input"
            placeholder="全文搜索关键词或正则（回车）..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </div>
        <div className="fsp-opts">
          <button
            type="button"
            className={`fsp-opt-btn ${caseSensitive ? 'is-active' : ''}`}
            onClick={() => setCaseSensitive((v) => !v)}
            title="区分大小写"
          >
            Aa
          </button>
          <button
            type="button"
            className={`fsp-opt-btn ${useRegex ? 'is-active' : ''}`}
            onClick={() => setUseRegex((v) => !v)}
            title="使用正则表达式"
          >
            .*
          </button>
          <button type="submit" className="fsp-run-btn" disabled={loading}>
            {loading ? '搜索中...' : '搜索'}
          </button>
        </div>
      </form>

      {error && <div className="files-error-box">{error}</div>}

      {result && (
        <div className="fsp-summary">
          命中 {result.totalMatches} 处 / {result.files.length} 个文件（扫描 {result.scannedFiles}{' '}
          文件{result.truncated ? '，已截断' : ''}）
        </div>
      )}

      <div className="fsp-results">
        {result && result.files.length === 0 ? (
          <div className="files-muted-box">未找到匹配内容</div>
        ) : (
          result?.files.map((file) => {
            const isCollapsed = collapsed.has(file.relPath);
            return (
              <div key={file.relPath} className="fsp-file-group">
                <button
                  type="button"
                  className="fsp-file-head"
                  onClick={() => toggleFile(file.relPath)}
                  title={file.relPath}
                >
                  {isCollapsed ? <IconChevronRight size={11} /> : <IconChevronDown size={11} />}
                  <span className="fsp-file-name">{file.fileName}</span>
                  <span className="fsp-file-path">{file.relPath}</span>
                  <span className="fsp-file-cnt">{file.matches.length}</span>
                </button>
                {!isCollapsed && (
                  <div className="fsp-match-list">
                    {file.matches.map((m, idx) => (
                      <button
                        key={`${file.relPath}-${m.lineNumber}-${idx}`}
                        type="button"
                        className="fsp-match-row"
                        onClick={(e) => onOpenMatch(file.relPath, m.lineNumber, e.shiftKey)}
                      >
                        <span className="fsp-line-no">{m.lineNumber}</span>
                        <span className="fsp-snippet">
                          {m.before}
                          {m.matched && <mark>{m.matched}</mark>}
                          {m.after}
                        </span>
                      </button>
                    ))}
                  </div>
                )}
              </div>
            );
          })
        )}
      </div>
    </div>
  );
};
