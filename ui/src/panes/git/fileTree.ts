import type { GitCommitFileDto, GitWorkingFileDto, GitWorkingSection } from '../../types/git';

export type FileBadgeChar = '+' | 'M' | '-' | 'R' | '!';
export type FileBadgeTone = 'add' | 'mod' | 'del' | 'rename' | 'conflict';
export type StagedState = 'staged' | 'unstaged' | 'untracked' | 'conflicted';

export interface FileTreeFileItem {
  path: string;
  name: string;
  origPath?: string | null;
  status: string;
  badge: FileBadgeChar;
  tone: FileBadgeTone;
  additions: number;
  deletions: number;
  isBinary: boolean;
  workingSection?: GitWorkingSection;
  stagedState?: StagedState;
}

export interface FileTreeNode {
  kind: 'dir' | 'file';
  id: string;
  name: string;
  depth: number;
  fileCount: number;
  children?: FileTreeNode[];
  file?: FileTreeFileItem;
}

export function classifyStatus(
  status: string,
  section?: GitWorkingSection,
): { badge: FileBadgeChar; tone: FileBadgeTone } {
  if (section === 'conflicted' || status === 'UU' || status === 'AA' || status === 'DD' || status === 'U') {
    return { badge: '!', tone: 'conflict' };
  }
  const ch = (status || 'M')[0].toUpperCase();
  if (section === 'untracked' || ch === 'A' || ch === '?') {
    return { badge: '+', tone: 'add' };
  }
  if (ch === 'D') {
    return { badge: '-', tone: 'del' };
  }
  if (ch === 'R' || ch === 'C') {
    return { badge: 'R', tone: 'rename' };
  }
  return { badge: 'M', tone: 'mod' };
}

export function normalizeSectionFiles(files: GitWorkingFileDto[]): FileTreeFileItem[] {
  return files.map((f) => {
    const { badge, tone } = classifyStatus(f.status, f.section);
    const slashIdx = f.path.lastIndexOf('/');
    const name = slashIdx === -1 ? f.path : f.path.slice(slashIdx + 1);
    return {
      path: f.path,
      name,
      origPath: f.origPath,
      status: f.status,
      badge,
      tone,
      additions: f.additions,
      deletions: f.deletions,
      isBinary: f.isBinary,
      workingSection: f.section,
      stagedState: f.section,
    };
  });
}

export function normalizeCommitFiles(files: GitCommitFileDto[]): FileTreeFileItem[] {
  return files.map((f) => {
    const { badge, tone } = classifyStatus(f.status);
    const slashIdx = f.path.lastIndexOf('/');
    const name = slashIdx === -1 ? f.path : f.path.slice(slashIdx + 1);
    return {
      path: f.path,
      name,
      origPath: f.origPath,
      status: f.status,
      badge,
      tone,
      additions: f.additions,
      deletions: f.deletions,
      isBinary: f.isBinary,
    };
  });
}

interface MutableDir {
  id: string;
  name: string;
  dirs: Map<string, MutableDir>;
  files: FileTreeFileItem[];
}

function naturalCompare(a: string, b: string): number {
  return a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' });
}

export function buildFileTree(items: FileTreeFileItem[]): FileTreeNode[] {
  const root: MutableDir = { id: '', name: '', dirs: new Map(), files: [] };

  for (const item of items) {
    const normalized = item.path.replace(/\\/g, '/');
    const parts = normalized.split('/').filter(Boolean);
    if (parts.length <= 1) {
      root.files.push(item);
      continue;
    }

    let cur = root;
    let acc = '';
    for (let i = 0; i < parts.length - 1; i++) {
      const seg = parts[i];
      acc = acc ? `${acc}/${seg}` : seg;
      let next = cur.dirs.get(seg);
      if (!next) {
        next = { id: acc, name: seg, dirs: new Map(), files: [] };
        cur.dirs.set(seg, next);
      }
      cur = next;
    }
    cur.files.push(item);
  }

  function finalize(dir: MutableDir, depth: number): FileTreeNode[] {
    const out: FileTreeNode[] = [];

    const sortedDirs = Array.from(dir.dirs.values()).sort((a, b) =>
      naturalCompare(a.name, b.name),
    );
    for (const sub of sortedDirs) {
      const children = finalize(sub, depth + 1);
      const fileCount = children.reduce((sum, n) => sum + n.fileCount, 0);
      out.push({
        kind: 'dir',
        id: sub.id,
        name: sub.name,
        depth,
        fileCount,
        children,
      });
    }

    const sortedFiles = dir.files.slice().sort((a, b) => naturalCompare(a.name, b.name));
    for (const file of sortedFiles) {
      out.push({
        kind: 'file',
        id: file.path,
        name: file.name,
        depth,
        fileCount: 1,
        file,
      });
    }

    return out;
  }

  return finalize(root, 0);
}
