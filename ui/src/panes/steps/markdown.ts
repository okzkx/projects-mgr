import { Marked, type Tokens } from 'marked';
import { escapeHtml, highlightCode } from './highlight';

function isSafeExternalUrl(href: string): boolean {
  return /^https?:\/\//i.test(href) || /^mailto:/i.test(href);
}

function isDataImageUrl(src: string): boolean {
  return /^data:image\/[a-z0-9.+-]+;base64,/i.test(src);
}

const CJK_PUNCT_RE = /[，。：；！？（）【】《》「」、·“”‘’—]/g;

/** 与纯 Rust 服务层 `src/service/steps.rs::slugify_heading` 保持一致的标题锚点生成 */
export function slugifyHeading(rawText: string): string {
  const stripped = rawText
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
    .replace(/[`*~]/g, '')
    .trim();

  let out = '';
  let lastDash = false;
  for (const ch of stripped) {
    if (/\s/.test(ch) || ch === '-') {
      if (out.length > 0 && !lastDash) {
        out += '-';
        lastDash = true;
      }
    } else if (/^[a-zA-Z0-9_]$/.test(ch)) {
      out += ch.toLowerCase();
      lastDash = false;
    } else if (ch.charCodeAt(0) > 127 && !CJK_PUNCT_RE.test(ch)) {
      CJK_PUNCT_RE.lastIndex = 0;
      out += ch;
      lastDash = false;
    } else {
      CJK_PUNCT_RE.lastIndex = 0;
    }
  }

  const trimmed = out.replace(/^-+|-+$/g, '');
  return trimmed || 'section';
}

export interface RenderedMarkdown {
  html: string;
  codeBlocks: string[];
  localImages: string[];
}

export function renderMarkdownSafe(markdownText: string): RenderedMarkdown {
  const codeBlocks: string[] = [];
  const localImages: string[] = [];
  const slugCounts = new Map<string, number>();
  const marked = new Marked({ gfm: true, breaks: false });

  marked.use({
    renderer: {
      html(token: Tokens.HTML | Tokens.Tag) {
        const text = token.text || '';
        const trimmed = text.trim();
        if (/^<br\s*\/?>$/i.test(trimmed)) return '<br />';
        if (/^<hr\s*\/?>$/i.test(trimmed)) return '<hr />';
        return `<span class="md-raw-html">${escapeHtml(text)}</span>`;
      },

      code(token: Tokens.Code) {
        const idx = codeBlocks.length;
        codeBlocks.push(token.text);
        const lang = (token.lang || '').trim().split(/\s+/)[0] || '';
        const label = lang || 'text';
        const highlighted = highlightCode(token.text, lang);
        return (
          `<div class="md-code-card">` +
          `<div class="md-code-header">` +
          `<span class="md-code-lang">${escapeHtml(label)}</span>` +
          `<button type="button" class="md-code-copy" data-copy-idx="${idx}" title="复制代码">复制</button>` +
          `</div>` +
          `<pre class="md-code-pre"><code class="hljs">${highlighted}</code></pre>` +
          `</div>`
        );
      },

      table(token: Tokens.Table) {
        let headerHtml = '<tr>';
        for (let i = 0; i < token.header.length; i += 1) {
          const cell = token.header[i];
          const align = token.align[i];
          const alignAttr = align ? ` style="text-align:${align}"` : '';
          headerHtml += `<th${alignAttr}>${this.parser.parseInline(cell.tokens)}</th>`;
        }
        headerHtml += '</tr>';

        let bodyHtml = '';
        for (const row of token.rows) {
          bodyHtml += '<tr>';
          for (let i = 0; i < row.length; i += 1) {
            const cell = row[i];
            const align = token.align[i];
            const alignAttr = align ? ` style="text-align:${align}"` : '';
            bodyHtml += `<td${alignAttr}>${this.parser.parseInline(cell.tokens)}</td>`;
          }
          bodyHtml += '</tr>';
        }
        return `<div class="md-table-wrap"><table><thead>${headerHtml}</thead><tbody>${bodyHtml}</tbody></table></div>`;
      },

      link(token: Tokens.Link) {
        const href = (token.href || '').trim();
        const titleAttr = token.title ? ` title="${escapeHtml(token.title)}"` : '';
        const body = this.parser.parseInline(token.tokens);
        if (!href) return body;
        if (href.startsWith('#')) {
          return `<a href="${escapeHtml(href)}" class="md-anchor-link"${titleAttr}>${body}</a>`;
        }
        if (isSafeExternalUrl(href)) {
          return `<a href="${escapeHtml(href)}" data-external-href="${escapeHtml(href)}" class="md-ext-link" target="_blank" rel="noreferrer"${titleAttr}>${body}</a>`;
        }
        if (/^(javascript|vbscript|data):/i.test(href)) {
          return `<span class="md-blocked-link">${body}</span>`;
        }
        return `<a href="#" data-local-href="${escapeHtml(href)}" class="md-local-link"${titleAttr}>${body}</a>`;
      },

      image(token: Tokens.Image) {
        const src = (token.href || '').trim();
        const alt = escapeHtml(token.text || '');
        const titleAttr = token.title ? ` title="${escapeHtml(token.title)}"` : '';
        if (!src) return '';
        if (isDataImageUrl(src)) {
          return `<img src="${escapeHtml(src)}" alt="${alt}"${titleAttr} class="md-img" />`;
        }
        if (/^https?:\/\//i.test(src)) {
          return `<a href="${escapeHtml(src)}" data-external-href="${escapeHtml(src)}" class="md-img-link" target="_blank" rel="noreferrer">${alt || escapeHtml(src)}</a>`;
        }
        if (/^(javascript|vbscript|data):/i.test(src)) return '';
        if (!localImages.includes(src)) localImages.push(src);
        return `<img data-local-img="${escapeHtml(src)}" alt="${alt}"${titleAttr} class="md-img md-img-loading" />`;
      },

      heading(token: Tokens.Heading) {
        const depth = token.depth;
        const body = this.parser.parseInline(token.tokens);
        const baseSlug = slugifyHeading(token.text || '');
        const count = (slugCounts.get(baseSlug) ?? 0) + 1;
        slugCounts.set(baseSlug, count);
        const slug = count === 1 ? baseSlug : `${baseSlug}-${count}`;
        return `<h${depth} id="${escapeHtml(slug)}">${body}</h${depth}>`;
      },
    },
  });

  const html = marked.parse(markdownText || '', { async: false }) as string;
  return { html, codeBlocks, localImages };
}

/** 轻量安全行内 Markdown 渲染（用于分段摘要、小步任务、待修复描述，彻底消除原样反引号） */
export function renderInlineMarkdownSafe(text: string): string {
  if (!text) return '';
  const marked = new Marked({ gfm: true, breaks: false });
  marked.use({
    renderer: {
      html(token: Tokens.HTML | Tokens.Tag) {
        return escapeHtml(token.text || '');
      },
      link(token: Tokens.Link) {
        const href = (token.href || '').trim();
        const titleAttr = token.title ? ` title="${escapeHtml(token.title)}"` : '';
        const body = this.parser.parseInline(token.tokens);
        if (!href) return body;
        if (isSafeExternalUrl(href)) {
          return `<a href="${escapeHtml(href)}" data-external-href="${escapeHtml(href)}" class="md-ext-link" target="_blank" rel="noreferrer"${titleAttr}>${body}</a>`;
        }
        if (/^(javascript|vbscript|data):/i.test(href)) {
          return `<span class="md-blocked-link">${body}</span>`;
        }
        return `<a href="#" data-local-href="${escapeHtml(href)}" class="md-local-link"${titleAttr}>${body}</a>`;
      },
    },
  });
  return marked.parseInline(text, { async: false }) as string;
}

export function resolveRelativeDocPath(baseRelPath: string, href: string): string {
  const cleanHref = href.split('#')[0].split('?')[0].trim();
  let decoded = cleanHref;
  try {
    decoded = decodeURIComponent(cleanHref);
  } catch {
    // 保留原字符串
  }
  if (decoded.startsWith('/')) {
    return decoded.replace(/^\/+/, '');
  }
  const baseDirParts = baseRelPath.replace(/\\/g, '/').split('/').slice(0, -1);
  const hrefParts = decoded.replace(/\\/g, '/').split('/');
  const out = [...baseDirParts];
  for (const seg of hrefParts) {
    if (!seg || seg === '.') continue;
    if (seg === '..') out.pop();
    else out.push(seg);
  }
  return out.join('/');
}
