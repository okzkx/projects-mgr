import React from 'react';

interface IconProps {
  size?: number;
  className?: string;
}

const baseProps = (size: number, className?: string) => ({
  width: size,
  height: size,
  viewBox: '0 0 16 16',
  fill: 'none',
  stroke: 'currentColor',
  strokeWidth: 1.5,
  strokeLinecap: 'round' as const,
  strokeLinejoin: 'round' as const,
  className,
  'aria-hidden': true,
});

export const IconSidebar: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <rect x="2" y="2.5" width="12" height="11" rx="1.8" />
    <line x1="6" y1="2.5" x2="6" y2="13.5" />
  </svg>
);

export const IconSteps: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M3 4h10M3 8h7M3 12h4" />
    <circle cx="12.5" cy="11.5" r="1.5" />
  </svg>
);

export const IconBranch: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <circle cx="4.5" cy="3.5" r="1.5" />
    <circle cx="4.5" cy="12.5" r="1.5" />
    <circle cx="11.5" cy="6" r="1.5" />
    <path d="M4.5 5v6M11.5 7.5c0 2.5-2 3-7 3" />
  </svg>
);

export const IconFiles: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M2.2 4.2a1.2 1.2 0 0 1 1.2-1.2h3l1.3 1.5h4.9a1.2 1.2 0 0 1 1.2 1.2v6.1a1.2 1.2 0 0 1-1.2 1.2H3.4a1.2 1.2 0 0 1-1.2-1.2V4.2z" />
  </svg>
);

export const IconOverview: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <rect x="2.2" y="2.2" width="4.8" height="4.8" rx="1" />
    <rect x="9" y="2.2" width="4.8" height="4.8" rx="1" />
    <rect x="2.2" y="9" width="4.8" height="4.8" rx="1" />
    <rect x="9" y="9" width="4.8" height="4.8" rx="1" />
  </svg>
);

export const IconPlus: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M8 3v10M3 8h10" />
  </svg>
);

export const IconRefresh: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M13 8a5 5 0 1 1-1.4-3.5" />
    <path d="M13 2.5v2.8h-2.8" />
  </svg>
);

export const IconSort: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M3 4.5h10M4.5 8h7M6.5 11.5h3" />
  </svg>
);

export const IconSearch: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <circle cx="7" cy="7" r="4.2" />
    <path d="M10.2 10.2 13.5 13.5" />
  </svg>
);

export const IconFilter: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M2.4 3.4H13.6L9.4 8.2V12.2L6.6 13.4V8.2L2.4 3.4Z" />
  </svg>
);

export const IconX: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M4 4l8 8M12 4l-8 8" />
  </svg>
);

export const IconPin: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M5.5 2.5h5l-.8 3.6 2 2v1.2H4.3V8.1l2-2-.8-3.6zM8 9.3v4.2" />
  </svg>
);

export const IconPinFilled: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 16 16"
    fill="currentColor"
    stroke="currentColor"
    strokeWidth={1.2}
    strokeLinecap="round"
    strokeLinejoin="round"
    className={className}
    aria-hidden="true"
  >
    <path d="M5.5 2.5h5l-.8 3.6 2 2v1.2H4.3V8.1l2-2-.8-3.6z" />
    <path d="M8 9.3v4.2" fill="none" strokeWidth={1.5} />
  </svg>
);

export const IconAlert: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg {...baseProps(size, className)}>
    <circle cx="8" cy="8" r="5.8" />
    <path d="M8 5.2v3.3M8 11h.01" />
  </svg>
);

export const IconCheck: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M3 8.2 6.2 11.5 13 4.5" />
  </svg>
);

export const IconFolderOpen: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M2 4.5a1.2 1.2 0 0 1 1.2-1.2h2.7l1.3 1.4h5.6a1.2 1.2 0 0 1 1.2 1.2v1.1H2V4.5z" />
    <path d="M2 7h12l-1 5.3a1.2 1.2 0 0 1-1.2 1H4.2a1.2 1.2 0 0 1-1.2-1L2 7z" />
  </svg>
);

export const IconTerminal: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <rect x="2" y="2.8" width="12" height="10.4" rx="1.6" />
    <path d="M4.8 6.2 7 8 4.8 9.8" />
    <path d="M8.5 9.8h2.7" />
  </svg>
);

export const IconCopy: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <rect x="5.4" y="5.4" width="8.2" height="8.2" rx="1.3" />
    <path d="M10.6 5.4V3.7a1.3 1.3 0 0 0-1.3-1.3H3.7a1.3 1.3 0 0 0-1.3 1.3v5.6a1.3 1.3 0 0 0 1.3 1.3h1.7" />
  </svg>
);

export const IconLocate: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <circle cx="8" cy="8" r="4.2" />
    <path d="M8 2v2M8 12v2M2 8h2M12 8h2" />
    <circle cx="8" cy="8" r="1.2" fill="currentColor" stroke="none" />
  </svg>
);

export const IconSplit: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <rect x="2" y="2.6" width="12" height="10.8" rx="1.5" />
    <line x1="8" y1="2.6" x2="8" y2="13.4" />
  </svg>
);

export const IconEdit: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M11.2 2.7a1.4 1.4 0 0 1 2 2L6.1 11.8l-3 .9.9-3 7.2-7z" />
  </svg>
);

export const IconArrowLeft: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M12.5 8H3.8M7.3 4.5 3.8 8l3.5 3.5" />
  </svg>
);

export const IconArrowRight: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M3.5 8h8.7M8.7 4.5 12.2 8l-3.5 3.5" />
  </svg>
);

export const IconCloudSync: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M4.5 11.8h7.2a2.6 2.6 0 0 0 .4-5.15A3.8 3.8 0 0 0 4.8 5.6a2.9 2.9 0 0 0-.3 6.2z" />
    <path d="M8 7.5v3.2M6.7 9.4 8 10.7l1.3-1.3" />
  </svg>
);

export const IconGitClone: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M8 2.4v6.8" />
    <path d="M5.2 6.6 8 9.4l2.8-2.8" />
    <path d="M2.6 10.5v1.6a1.3 1.3 0 0 0 1.3 1.3h8.2a1.3 1.3 0 0 0 1.3-1.3v-1.6" />
  </svg>
);

export const IconChevronRight: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M6 3.5 10.5 8 6 12.5" />
  </svg>
);

export const IconPull: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M8 3.25v8.25" />
    <path d="M4.5 8.25L8 11.75l3.5-3.5" />
    <path d="M3.25 13.5h9.5" />
  </svg>
);

export const IconPush: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M8 11.75V3.5" />
    <path d="M4.5 6.75L8 3.25l3.5 3.5" />
    <path d="M3.25 13.5h9.5" />
  </svg>
);

export const IconSettings: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <circle cx="8" cy="8" r="2.3" />
    <path d="M8 1.9v1.5M8 12.6v1.5M1.9 8h1.5M12.6 8h1.5M3.7 3.7l1.1 1.1M11.2 11.2l1.1 1.1M12.3 3.7l-1.1 1.1M4.8 11.2l-1.1 1.1" />
  </svg>
);

export const IconPalette: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M8 2.2a5.8 5.8 0 1 0 0 11.6h.9a1.4 1.4 0 0 0 1-2.4 1.3 1.3 0 0 1 .9-2.2h1.3A1.9 1.9 0 0 0 14 7.3 5.5 5.5 0 0 0 8 2.2z" />
    <circle cx="5.2" cy="6.6" r="0.6" fill="currentColor" stroke="none" />
    <circle cx="7.8" cy="4.9" r="0.6" fill="currentColor" stroke="none" />
    <circle cx="10.5" cy="6.2" r="0.6" fill="currentColor" stroke="none" />
  </svg>
);

export const IconSliders: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M2.5 4.2h11M2.5 8h11M2.5 11.8h11" />
    <circle cx="5.5" cy="4.2" r="1.4" fill="var(--bg-rail, #fff)" />
    <circle cx="10.5" cy="8" r="1.4" fill="var(--bg-rail, #fff)" />
    <circle cx="6.8" cy="11.8" r="1.4" fill="var(--bg-rail, #fff)" />
  </svg>
);

export const IconCpu: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <rect x="4.2" y="4.2" width="7.6" height="7.6" rx="1.2" />
    <path d="M6.4 2v2.2M9.6 2v2.2M6.4 11.8V14M9.6 11.8V14M2 6.4h2.2M2 9.6h2.2M11.8 6.4H14M11.8 9.6H14" />
  </svg>
);

export const IconSpark: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M8 2.2 9.5 6.5 13.8 8 9.5 9.5 8 13.8 6.5 9.5 2.2 8 6.5 6.5Z" />
  </svg>
);

export const IconDatabase: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <ellipse cx="8" cy="4.2" rx="4.8" ry="1.8" />
    <path d="M3.2 4.2v7.6c0 1 2.15 1.8 4.8 1.8s4.8-.8 4.8-1.8V4.2" />
    <path d="M3.2 8c0 1 2.15 1.8 4.8 1.8s4.8-.8 4.8-1.8" />
  </svg>
);

export const IconWinMinimize: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 12 12"
    fill="none"
    stroke="currentColor"
    strokeWidth={1.15}
    strokeLinecap="round"
    className={className}
    aria-hidden="true"
  >
    <line x1="2" y1="6" x2="10" y2="6" />
  </svg>
);

export const IconWinMaximize: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 12 12"
    fill="none"
    stroke="currentColor"
    strokeWidth={1.15}
    strokeLinejoin="round"
    className={className}
    aria-hidden="true"
  >
    <rect x="2.1" y="2.1" width="7.8" height="7.8" rx="1.1" />
  </svg>
);

export const IconWinRestore: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 12 12"
    fill="none"
    stroke="currentColor"
    strokeWidth={1.15}
    strokeLinecap="round"
    strokeLinejoin="round"
    className={className}
    aria-hidden="true"
  >
    <rect x="2" y="3.8" width="6.2" height="6.2" rx="0.9" />
    <path d="M4.1 3.8V2.8a0.8 0.8 0 0 1 0.8-0.8h4.3a0.8 0.8 0 0 1 0.8 0.8v4.3a0.8 0.8 0 0 1-0.8 0.8H8.2" />
  </svg>
);

export const IconWinClose: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 12 12"
    fill="none"
    stroke="currentColor"
    strokeWidth={1.2}
    strokeLinecap="round"
    className={className}
    aria-hidden="true"
  >
    <path d="M2.5 2.5l7 7M9.5 2.5l-7 7" />
  </svg>
);
