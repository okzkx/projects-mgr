import React from 'react';

interface IconProps {
  size?: number;
  className?: string;
}

const base = (size: number, className?: string) => ({
  width: size,
  height: size,
  viewBox: '0 0 16 16',
  fill: 'none',
  stroke: 'currentColor',
  strokeWidth: 1.5,
  strokeLinecap: 'round' as const,
  strokeLinejoin: 'round' as const,
  className,
});

export const IconRoadmap: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...base(size, className)}>
    <circle cx="4" cy="3.5" r="1.5" />
    <circle cx="4" cy="12.5" r="1.5" />
    <circle cx="12" cy="8" r="1.5" />
    <path d="M4 5v6M5.5 3.5h3.5a2 2 0 0 1 2 2v1" />
  </svg>
);

export const IconFixes: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...base(size, className)}>
    <path d="M10.5 3.5a3 3 0 0 0-3.8 3.8L3 11l2 2 3.7-3.7a3 3 0 0 0 3.8-3.8l-1.8 1.8-1.5-1.5 1.3-2.3Z" />
  </svg>
);

export const IconExtensions: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...base(size, className)}>
    <rect x="2.2" y="2.2" width="4.8" height="4.8" rx="1" />
    <rect x="9" y="2.2" width="4.8" height="4.8" rx="1" />
    <rect x="2.2" y="9" width="4.8" height="4.8" rx="1" />
    <path d="M11.4 9v4.8M9 11.4h4.8" />
  </svg>
);

export const IconNotes: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...base(size, className)}>
    <path d="M3.5 2.5h6.5l2.5 2.5v8.5h-9z" />
    <path d="M9.5 2.5v3h3M5.5 8h5M5.5 10.5h3.5" />
  </svg>
);

export const IconSearch: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...base(size, className)}>
    <circle cx="7" cy="7" r="4.5" />
    <path d="m10.5 10.5 3 3" />
  </svg>
);

export const IconRefresh: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...base(size, className)}>
    <path d="M13 8a5 5 0 1 1-1.3-3.4" />
    <path d="M13 2.8v2.7h-2.7" />
  </svg>
);

export const IconCheck: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg {...base(size, className)} strokeWidth={2}>
    <path d="M3.2 8.2 6.4 11.3 12.8 4.8" />
  </svg>
);

export const IconChevronRight: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...base(size, className)}>
    <path d="m6 3.5 4.5 4.5L6 12.5" />
  </svg>
);

export const IconChevronDown: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...base(size, className)}>
    <path d="m3.5 6 4.5 4.5L12.5 6" />
  </svg>
);

export const IconArrowLeft: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...base(size, className)}>
    <path d="M12.5 8H3.5M7 4.5 3.5 8 7 11.5" />
  </svg>
);

export const IconClose: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...base(size, className)}>
    <path d="m4 4 8 8M12 4l-8 8" />
  </svg>
);

export const IconBranch: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg {...base(size, className)}>
    <circle cx="4.5" cy="3.5" r="1.5" />
    <circle cx="4.5" cy="12.5" r="1.5" />
    <circle cx="11.5" cy="5.5" r="1.5" />
    <path d="M4.5 5v6M11.5 7v1.2a2.5 2.5 0 0 1-2.5 2.5H4.5" />
  </svg>
);

export const IconCommit: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg {...base(size, className)}>
    <circle cx="8" cy="8" r="2.5" />
    <path d="M2 8h3.5M10.5 8H14" />
  </svg>
);

export const IconToc: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...base(size, className)}>
    <path d="M3 4h10M3 8h7M3 12h9" />
  </svg>
);

export const IconCode: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...base(size, className)}>
    <path d="m5.5 4.5-3 3.5 3 3.5M10.5 4.5l3 3.5-3 3.5" />
  </svg>
);

export const IconBook: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...base(size, className)}>
    <path d="M3 3h4a2 2 0 0 1 2 2v8a1.5 1.5 0 0 0-1.5-1.5H3V3Z" />
    <path d="M13 3H9a2 2 0 0 0-2 2v8a1.5 1.5 0 0 1 1.5-1.5H13V3Z" />
  </svg>
);

export const IconSparkle: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...base(size, className)}>
    <path d="M8 2.2 9.4 6.6 13.8 8 9.4 9.4 8 13.8 6.6 9.4 2.2 8 6.6 6.6 8 2.2Z" />
  </svg>
);

export const IconPlay: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg {...base(size, className)}>
    <path d="M4.5 3.2 12.2 8 4.5 12.8V3.2Z" fill="currentColor" stroke="none" />
  </svg>
);

export const IconExternal: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...base(size, className)}>
    <path d="M9.5 2.5h4v4M13.5 2.5 7.5 8.5M12 9v3.5a1 1 0 0 1-1 1H3.5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1H7" />
  </svg>
);

export const IconCopy: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg {...base(size, className)}>
    <rect x="5.5" y="5.5" width="8" height="8" rx="1.2" />
    <path d="M3.5 10.5H3a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1h6.5a1 1 0 0 1 1 1v.5" />
  </svg>
);

export const IconFile: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg {...base(size, className)}>
    <path d="M4 2.2h5.5L12.5 5.2v8.6H4V2.2Z" />
    <path d="M9.5 2.2v3h3" />
  </svg>
);

export const IconMerge: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg {...base(size, className)}>
    <circle cx="4.5" cy="3.5" r="1.5" />
    <circle cx="11.5" cy="3.5" r="1.5" />
    <circle cx="4.5" cy="12.5" r="1.5" />
    <path d="M4.5 5v6M11.5 5v1.5a3 3 0 0 1-3 3h-4" />
  </svg>
);
