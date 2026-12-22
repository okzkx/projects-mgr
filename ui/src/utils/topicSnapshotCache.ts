import type { FilesEntryDto, FilesGitBadgesDto } from '../types/files';
import type { GitLoadBundleDto } from '../types/git';
import type { StepsWorkspaceDto } from '../types/steps';
import { pathCompareKey } from '../types/workspace';

/** 前端轻量按项目 LRU 内存快照上限（保留最近访问的 8 个项目） */
const MAX_SNAPSHOT_PROJECTS = 8;

export interface FilesRootSnapshot {
  rootEntries: FilesEntryDto[];
  gitBadges: FilesGitBadgesDto | null;
  showHidden: boolean;
  cachedAtMs: number;
}

class BoundedLruMap<V> {
  private readonly map = new Map<string, V>();
  private readonly limit: number;

  constructor(limit: number) {
    this.limit = limit;
  }

  get(rawPath: string): V | undefined {
    const key = pathCompareKey(rawPath);
    if (!key) return undefined;
    const val = this.map.get(key);
    if (val === undefined) return undefined;
    // 刷新 LRU 顺序
    this.map.delete(key);
    this.map.set(key, val);
    return val;
  }

  set(rawPath: string, value: V): void {
    const key = pathCompareKey(rawPath);
    if (!key) return;
    if (this.map.has(key)) {
      this.map.delete(key);
    }
    this.map.set(key, value);
    while (this.map.size > this.limit) {
      const oldest = this.map.keys().next().value;
      if (oldest !== undefined) {
        this.map.delete(oldest);
      } else {
        break;
      }
    }
  }

  delete(rawPath: string): void {
    const key = pathCompareKey(rawPath);
    if (key) {
      this.map.delete(key);
    }
  }

  clear(): void {
    this.map.clear();
  }
}

const stepsSnapshots = new BoundedLruMap<StepsWorkspaceDto>(MAX_SNAPSHOT_PROJECTS);
const gitBundleSnapshots = new BoundedLruMap<GitLoadBundleDto>(MAX_SNAPSHOT_PROJECTS);
const filesRootSnapshots = new BoundedLruMap<FilesRootSnapshot>(MAX_SNAPSHOT_PROJECTS);

export function getCachedStepsSnapshot(repoPath: string): StepsWorkspaceDto | undefined {
  return stepsSnapshots.get(repoPath);
}

export function setCachedStepsSnapshot(repoPath: string, dto: StepsWorkspaceDto): void {
  stepsSnapshots.set(repoPath, dto);
}

export function getCachedGitBundleSnapshot(repoPath: string): GitLoadBundleDto | undefined {
  return gitBundleSnapshots.get(repoPath);
}

export function setCachedGitBundleSnapshot(repoPath: string, dto: GitLoadBundleDto): void {
  gitBundleSnapshots.set(repoPath, dto);
}

export function getCachedFilesRootSnapshot(repoPath: string): FilesRootSnapshot | undefined {
  return filesRootSnapshots.get(repoPath);
}

export function setCachedFilesRootSnapshot(repoPath: string, snap: FilesRootSnapshot): void {
  filesRootSnapshots.set(repoPath, snap);
}

export function invalidateProjectFrontendSnapshots(repoPath: string): void {
  stepsSnapshots.delete(repoPath);
  gitBundleSnapshots.delete(repoPath);
  filesRootSnapshots.delete(repoPath);
}

export function clearAllFrontendSnapshots(): void {
  stepsSnapshots.clear();
  gitBundleSnapshots.clear();
  filesRootSnapshots.clear();
}
