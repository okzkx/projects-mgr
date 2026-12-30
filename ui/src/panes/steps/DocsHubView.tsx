import React, { useMemo, useState } from 'react';
import type {
  StepsDocKindKey,
  StepsNoteDto,
  StepsNoteStepRefDto,
  StepsWorkspaceDto,
} from '../../types/steps';
import { IconCheck, IconChevronDown, IconChevronRight } from './StepsIcons';

interface DocsHubViewProps {
  workspace: StepsWorkspaceDto;
  onOpenDoc: (relPath: string) => void;
}

type Perspective = 'topic' | 'step' | 'kind';
type KindFilter = 'all' | 'research' | 'design' | 'report';

interface FlatNoteGroup {
  key: string;
  label: string;
  completed: boolean;
  stepId: number | null;
  items: StepsNoteDto[];
}

interface TopicTreeNode {
  key: string;
  pathKey: string;
  label: string;
  depth: number;
  directItems: StepsNoteDto[];
  children: TopicTreeNode[];
  totalCount: number;
  readmePath: string | null;
}

const CAT_META: Array<{ key: 'research' | 'design' | 'report'; label: string }> = [
  { key: 'research', label: '调研分析' },
  { key: 'design', label: '原理设计' },
  { key: 'report', label: '复盘验收' },
];

const compareZhNatural = (a: string, b: string): number =>
  a.localeCompare(b, 'zh-Hans-CN', { numeric: true, sensitivity: 'base' });

const compareOrderThenZh = (
  orderA: number | null | undefined,
  orderB: number | null | undefined,
  labelA: string,
  labelB: string,
): number => {
  const hasA = typeof orderA === 'number' && Number.isFinite(orderA);
  const hasB = typeof orderB === 'number' && Number.isFinite(orderB);
  if (hasA && hasB && orderA !== orderB) return orderA - orderB;
  if (hasA !== hasB) return hasA ? -1 : 1;
  return compareZhNatural(labelA, labelB);
};

function getNoteTopicPath(note: StepsNoteDto): string[] {
  if (note.topicPath && note.topicPath.length > 0) {
    return note.topicPath;
  }
  return [note.topicGroup || '通用项目笔记'];
}

function getNoteStepRefs(note: StepsNoteDto): StepsNoteStepRefDto[] {
  if (note.stepRefs && note.stepRefs.length > 0) {
    return note.stepRefs;
  }
  if (note.stepId !== null) {
    return [
      {
        stepId: note.stepId,
        stepTitle: note.stepTitle ?? '',
        stepCompleted: note.stepCompleted,
        segmentId: note.segmentId,
      },
    ];
  }
  return [];
}

function buildTopicTree(
  notes: StepsNoteDto[],
  folderReadmes: Record<string, string>,
  folderOrders: Record<string, number>,
  keyPrefix: string,
): TopicTreeNode[] {
  interface MutableNode {
    key: string;
    pathKey: string;
    label: string;
    depth: number;
    directItems: StepsNoteDto[];
    childrenMap: Map<string, MutableNode>;
  }

  const rootChildren = new Map<string, MutableNode>();

  for (const note of notes) {
    const segments = getNoteTopicPath(note);
    let currentMap = rootChildren;
    let targetNode: MutableNode | null = null;
    const accSegments: string[] = [];

    for (let i = 0; i < segments.length; i += 1) {
      const seg = segments[i] || '未分类';
      accSegments.push(seg);
      const pathKey = accSegments.join('/');
      let node = currentMap.get(seg);
      if (!node) {
        node = {
          key: `${keyPrefix}:${pathKey}`,
          pathKey,
          label: seg,
          depth: i,
          directItems: [],
          childrenMap: new Map(),
        };
        currentMap.set(seg, node);
      }
      targetNode = node;
      currentMap = node.childrenMap;
    }

    if (targetNode) {
      targetNode.directItems.push(note);
    }
  }

  const finalize = (map: Map<string, MutableNode>): TopicTreeNode[] => {
    const nodes: TopicTreeNode[] = [];
    for (const m of map.values()) {
      const children = finalize(m.childrenMap);
      const directItems = [...m.directItems].sort((a, b) =>
        compareOrderThenZh(a.sortOrder, b.sortOrder, a.title, b.title),
      );
      const totalCount =
        directItems.length + children.reduce((sum, child) => sum + child.totalCount, 0);
      nodes.push({
        key: m.key,
        pathKey: m.pathKey,
        label: m.label,
        depth: m.depth,
        directItems,
        children,
        totalCount,
        readmePath: folderReadmes[m.pathKey] ?? null,
      });
    }
    nodes.sort((a, b) =>
      compareOrderThenZh(folderOrders[a.pathKey], folderOrders[b.pathKey], a.label, b.label),
    );
    return nodes;
  };

  return finalize(rootChildren);
}

export const DocsHubView: React.FC<DocsHubViewProps> = ({ workspace, onOpenDoc }) => {
  const [perspective, setPerspective] = useState<Perspective>('topic');
  const [kindFilter, setKindFilter] = useState<KindFilter>('all');
  const [query, setQuery] = useState('');
  const [completedStepsExpanded, setCompletedStepsExpanded] = useState(false);
  const [stepExtrasExpanded, setStepExtrasExpanded] = useState(false);
  const [expandedGroups, setExpandedGroups] = useState<Record<string, boolean>>({});
  const [allExpanded, setAllExpanded] = useState(true);

  const folderReadmes = workspace.noteFolderReadmes ?? {};
  const folderOrders = workspace.noteFolderOrders ?? {};
  const rootIndexDoc = folderReadmes['.'] ?? folderReadmes[''] ?? null;

  const nonPlanNotes = useMemo(
    () => workspace.notes.filter((n) => n.kind !== 'plan'),
    [workspace.notes],
  );

  const counts = useMemo(() => {
    const map: Record<StepsDocKindKey, number> = {
      plan: 0,
      research: 0,
      design: 0,
      report: 0,
    };
    for (const n of nonPlanNotes) {
      map[n.kind] = (map[n.kind] ?? 0) + 1;
    }
    return map;
  }, [nonPlanNotes]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return nonPlanNotes.filter((n) => {
      if (kindFilter !== 'all' && n.kind !== kindFilter) return false;
      if (q) {
        const topicTrail = getNoteTopicPath(n).join(' / ');
        const stepTitles = getNoteStepRefs(n)
          .map((s) => `步骤${s.stepId} ${s.stepTitle}`)
          .join(' ');
        const hay =
          `${n.title} ${n.relPath} ${n.topicGroup} ${topicTrail} ${n.kindLabel} ${stepTitles}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [kindFilter, nonPlanNotes, query]);

  // 按专题视角：优先展示 `notes_root` 多级分类目录树；步骤目录内附带的非计划笔记单独归组，绝不劫持专题分类
  const topicPartition = useMemo(() => {
    const notesRootItems: StepsNoteDto[] = [];
    const stepLocalItems: StepsNoteDto[] = [];
    for (const n of filtered) {
      if (n.fromNotesRoot) {
        notesRootItems.push(n);
      } else {
        stepLocalItems.push(n);
      }
    }
    const hasNotesRoot = notesRootItems.length > 0;
    const primaryTree = buildTopicTree(
      hasNotesRoot ? notesRootItems : stepLocalItems,
      hasNotesRoot ? folderReadmes : {},
      hasNotesRoot ? folderOrders : {},
      hasNotesRoot ? 'topic' : 'steplocal',
    );
    const extraStepTree =
      hasNotesRoot && stepLocalItems.length > 0
        ? buildTopicTree(stepLocalItems, {}, {}, 'stepextra')
        : [];
    return {
      hasNotesRoot,
      primaryTree,
      extraStepTree,
      extraStepCount: stepLocalItems.length,
    };
  }, [filtered, folderOrders, folderReadmes]);

  // 按步骤 / 按类型视角分组
  const flatGrouped = useMemo<FlatNoteGroup[]>(() => {
    if (perspective === 'topic') return [];
    const map = new Map<string, FlatNoteGroup>();
    for (const n of filtered) {
      if (perspective === 'step') {
        const refs = getNoteStepRefs(n);
        if (refs.length > 0) {
          const seenStepIds = new Set<number>();
          for (const sr of refs) {
            if (seenStepIds.has(sr.stepId)) continue;
            seenStepIds.add(sr.stepId);
            const key = `step-${String(sr.stepId).padStart(3, '0')}`;
            const label = `步骤 ${String(sr.stepId).padStart(2, '0')} · ${sr.stepTitle}`;
            const existing = map.get(key) ?? {
              key,
              label,
              completed: sr.stepCompleted,
              stepId: sr.stepId,
              items: [],
            };
            existing.items.push(n);
            map.set(key, existing);
          }
        } else {
          const key = 'zzz-standalone';
          const existing = map.get(key) ?? {
            key,
            label: '项目级独立笔记',
            completed: false,
            stepId: null,
            items: [],
          };
          existing.items.push(n);
          map.set(key, existing);
        }
      } else {
        const key = n.kind;
        const label = n.kindLabel;
        const existing = map.get(key) ?? {
          key,
          label,
          completed: false,
          stepId: null,
          items: [],
        };
        existing.items.push(n);
        map.set(key, existing);
      }
    }
    return Array.from(map.values()).sort((a, b) => a.key.localeCompare(b.key));
  }, [filtered, perspective]);

  const completedGroups = useMemo(
    () => (perspective === 'step' ? flatGrouped.filter((g) => g.completed) : []),
    [flatGrouped, perspective],
  );
  const activeGroups = useMemo(
    () => (perspective === 'step' ? flatGrouped.filter((g) => !g.completed) : flatGrouped),
    [flatGrouped, perspective],
  );

  const isSearching = query.trim().length > 0;

  const isGroupOpen = (key: string): boolean => {
    if (isSearching) return true;
    if (expandedGroups[key] !== undefined) return expandedGroups[key];
    return allExpanded;
  };

  const toggleGroup = (key: string) => {
    setExpandedGroups((prev) => {
      const current = prev[key] !== undefined ? prev[key] : allExpanded;
      return { ...prev, [key]: !current };
    });
  };

  const handleToggleAll = () => {
    const next = !allExpanded;
    setAllExpanded(next);
    setExpandedGroups({});
  };

  const totalNotes = nonPlanNotes.length;

  const renderNoteRow = (note: StepsNoteDto, showTopicTrail: boolean) => {
    const topicTrail = getNoteTopicPath(note).join(' / ');
    return (
      <button
        key={note.relPath}
        type="button"
        className="note-item-row"
        onClick={() => onOpenDoc(note.relPath)}
      >
        <span className={`doc-cat-pill cat-${note.kind}`}>{note.kindLabel}</span>
        <div className="note-item-main">
          <div className="note-item-title">{note.title}</div>
          <div className="note-item-meta">
            {showTopicTrail && topicTrail && (
              <span className="note-meta-topic">{topicTrail}</span>
            )}
            {note.segmentId && <span className="note-meta-sub mono">{note.segmentId}</span>}
            <span className="doc-row-path mono">{note.relPath}</span>
          </div>
        </div>
        <IconChevronRight size={12} className="doc-row-arrow" />
      </button>
    );
  };

  const renderSubtreeNode = (node: TopicTreeNode): React.ReactNode => {
    const open = isGroupOpen(node.key);
    return (
      <div key={node.key} className={`note-subtree-node ${open ? 'is-expanded' : ''}`}>
        <div className="note-subtree-head-row">
          <button
            type="button"
            className="note-subtree-head"
            onClick={() => toggleGroup(node.key)}
          >
            <span className="note-group-chevron">
              {open ? <IconChevronDown size={12} /> : <IconChevronRight size={12} />}
            </span>
            <span className="note-subtree-title">{node.label}</span>
            <span className="note-group-count mono">{node.totalCount}</span>
          </button>
          {node.readmePath && (
            <button
              type="button"
              className="note-folder-readme-btn"
              title={`打开「${node.label}」目录导览`}
              onClick={() => onOpenDoc(node.readmePath!)}
            >
              导览
            </button>
          )}
        </div>

        {open && (
          <div className="note-subtree-body">
            {node.directItems.length > 0 && (
              <div className="note-group-list">
                {node.directItems.map((note) => renderNoteRow(note, false))}
              </div>
            )}
            {node.children.length > 0 && (
              <div className="note-subtree-children">
                {node.children.map((child) => renderSubtreeNode(child))}
              </div>
            )}
          </div>
        )}
      </div>
    );
  };

  const renderTopTopicCard = (node: TopicTreeNode) => {
    const open = isGroupOpen(node.key);
    return (
      <section key={node.key} className={`note-group-card ${open ? 'is-expanded' : ''}`}>
        <div className="note-group-head-row">
          <button
            type="button"
            className="note-group-head"
            onClick={() => toggleGroup(node.key)}
          >
            <span className="note-group-chevron">
              {open ? <IconChevronDown size={13} /> : <IconChevronRight size={13} />}
            </span>
            <span className="note-group-title">{node.label}</span>
            <span className="note-group-count mono">{node.totalCount}</span>
          </button>
          {node.readmePath && (
            <button
              type="button"
              className="note-folder-readme-btn"
              title={`打开「${node.label}」目录导览`}
              onClick={() => onOpenDoc(node.readmePath!)}
            >
              导览
            </button>
          )}
        </div>

        {open && (
          <div className="note-group-body">
            {node.directItems.length > 0 && (
              <div className="note-group-list">
                {node.directItems.map((note) => renderNoteRow(note, false))}
              </div>
            )}
            {node.children.length > 0 && (
              <div className="note-subtree-stack">
                {node.children.map((child) => renderSubtreeNode(child))}
              </div>
            )}
          </div>
        )}
      </section>
    );
  };

  const renderFlatGroupCard = (group: FlatNoteGroup) => {
    const open = isGroupOpen(group.key);
    return (
      <section key={group.key} className={`note-group-card ${open ? 'is-expanded' : ''}`}>
        <div className="note-group-head-row">
          <button
            type="button"
            className="note-group-head"
            onClick={() => toggleGroup(group.key)}
          >
            <span className="note-group-chevron">
              {open ? <IconChevronDown size={13} /> : <IconChevronRight size={13} />}
            </span>
            <span className="note-group-title">{group.label}</span>
            <span className="note-group-count mono">{group.items.length}</span>
          </button>
        </div>

        {open && (
          <div className="note-group-body">
            <div className="note-group-list">
              {group.items.map((note) => renderNoteRow(note, true))}
            </div>
          </div>
        )}
      </section>
    );
  };

  return (
    <div className="ledger-view">
      {/* Proportional 3-color Notes Hero Card */}
      <section className="hero-card notes-hero">
        <div className="hero-top">
          <div className="hero-title-group">
            <span className="hero-eyebrow mono">PROJECT NOTES</span>
            <h2 className="hero-title">三视角分类项目笔记库</h2>
          </div>
          <div className="hero-ratio">
            <span className="notes-hero-total mono">{totalNotes}</span>
            <span className="hero-ratio-sub">篇笔记（不含施工计划）</span>
          </div>
        </div>

        {totalNotes > 0 && (
          <div className="progress-track notes-dist-track">
            {CAT_META.filter((c) => counts[c.key] > 0).map((c) => (
              <button
                key={c.key}
                type="button"
                className={`progress-seg seg-cat-${c.key} ${
                  kindFilter !== 'all' && kindFilter !== c.key ? 'is-dimmed' : ''
                }`}
                style={{ width: `${(counts[c.key] / totalNotes) * 100}%` }}
                title={`${c.label}：${counts[c.key]} 篇`}
                onClick={() => setKindFilter(kindFilter === c.key ? 'all' : c.key)}
              />
            ))}
          </div>
        )}

        <div className="hero-legend notes-hero-legend">
          {CAT_META.map((c) => (
            <button
              key={c.key}
              type="button"
              className={`notes-legend-btn ${kindFilter === c.key ? 'is-active' : ''}`}
              onClick={() => setKindFilter(kindFilter === c.key ? 'all' : c.key)}
            >
              <i className={`dot dot-cat-${c.key}`} />
              <span>{c.label}</span>
              <b className="mono">{counts[c.key]}</b>
            </button>
          ))}
        </div>
      </section>

      {/* Toolbar: Group Switch + Expand/Collapse All + Root Index + Search */}
      <div className="notes-toolbar">
        <div className="notes-group-switch" role="group" aria-label="笔记归类视角">
          {(
            [
              ['topic', '按专题'],
              ['step', '按步骤'],
              ['kind', '按类型'],
            ] as const
          ).map(([key, label]) => (
            <button
              key={key}
              type="button"
              className={`notes-mode-btn ${perspective === key ? 'is-active' : ''}`}
              onClick={() => setPerspective(key)}
            >
              {label}
            </button>
          ))}
        </div>

        <button type="button" className="notes-expand-all-btn" onClick={handleToggleAll}>
          {allExpanded ? '收起全部' : '展开全部'}
        </button>

        {rootIndexDoc && (
          <button
            type="button"
            className="notes-expand-all-btn"
            title={`打开笔记总导航：${rootIndexDoc}`}
            onClick={() => onOpenDoc(rootIndexDoc)}
          >
            总导航
          </button>
        )}

        <input
          type="text"
          className="ledger-search"
          placeholder="筛选笔记标题、分层专题或路径..."
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      </div>

      {nonPlanNotes.length === 0 ? (
        <div className="steps-muted-box">
          当前项目的 `.agents/steps` 与声明笔记目录下暂无调研、设计或验收类笔记。
        </div>
      ) : filtered.length === 0 ? (
        <div className="steps-muted-box">没有匹配当前筛选条件的笔记。</div>
      ) : perspective === 'topic' ? (
        <div className="note-group-stack">
          {topicPartition.primaryTree.map(renderTopTopicCard)}

          {topicPartition.extraStepTree.length > 0 && (
            <div className="notes-completed-fold">
              <button
                type="button"
                className={`completed-fold-bar notes-fold-bar ${
                  stepExtrasExpanded || isSearching ? 'is-expanded' : ''
                }`}
                onClick={() => setStepExtrasExpanded((v) => !v)}
              >
                <div className="fold-main">
                  <span className="fold-label">步骤目录附带笔记（.agents/steps）</span>
                  <span className="fold-meta mono">
                    {topicPartition.extraStepTree.length} 组 · {topicPartition.extraStepCount} 篇
                  </span>
                </div>
                <span className="fold-action">
                  {stepExtrasExpanded || isSearching ? '收起' : '展开'}
                </span>
              </button>
              {(stepExtrasExpanded || isSearching) && (
                <div className="notes-fold-children note-group-stack">
                  {topicPartition.extraStepTree.map(renderTopTopicCard)}
                </div>
              )}
            </div>
          )}
        </div>
      ) : (
        <div className="note-group-stack">
          {completedGroups.length > 0 && (
            <div className="notes-completed-fold">
              <button
                type="button"
                className={`completed-fold-bar notes-fold-bar ${
                  completedStepsExpanded ? 'is-expanded' : ''
                }`}
                onClick={() => setCompletedStepsExpanded((v) => !v)}
              >
                <div className="fold-main">
                  <span className="notes-fold-check">
                    <IconCheck size={9} />
                  </span>
                  <span className="fold-label">已收官步骤的历史笔记</span>
                  <span className="fold-meta mono">
                    {completedGroups.length} 组 ·{' '}
                    {completedGroups.reduce((s, g) => s + g.items.length, 0)} 篇
                  </span>
                </div>
                <span className="fold-action">{completedStepsExpanded ? '收起' : '展开'}</span>
              </button>
              {completedStepsExpanded && (
                <div className="notes-fold-children note-group-stack">
                  {completedGroups.map(renderFlatGroupCard)}
                </div>
              )}
            </div>
          )}

          {activeGroups.map(renderFlatGroupCard)}
        </div>
      )}
    </div>
  );
};
