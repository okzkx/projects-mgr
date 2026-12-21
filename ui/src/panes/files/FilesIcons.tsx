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
  strokeWidth: 1.45,
  strokeLinecap: 'round' as const,
  strokeLinejoin: 'round' as const,
  className,
});

export const IconFolder: React.FC<IconProps & { open?: boolean }> = ({
  size = 14,
  open,
  className,
}) => (
  <svg {...base(size, className)} style={{ color: 'var(--tree-folder)' }}>
    {open ? (
      <path
        d="M1.8 4.2a1.1 1.1 0 0 1 1.1-1.1h3.2l1.2 1.4h5.8a1.1 1.1 0 0 1 1.1 1.1v.9H2.8L1.8 12.6V4.2Zm1 2.3h11.4l-1.1 6.1a1 1 0 0 1-1 .8H2.8a.9.9 0 0 1-.9-1.1l.9-5.8Z"
        fill="currentColor"
        fillOpacity={0.22}
      />
    ) : (
      <path
        d="M2 4.1A1.1 1.1 0 0 1 3.1 3h3.2l1.3 1.5h5.3A1.1 1.1 0 0 1 14 5.6v6.7a1.1 1.1 0 0 1-1.1 1.1H3.1A1.1 1.1 0 0 1 2 12.3V4.1Z"
        fill="currentColor"
        fillOpacity={0.22}
      />
    )}
  </svg>
);

export const FileTypeIcon: React.FC<{
  name: string;
  ext: string | null;
  isDir: boolean;
  isOpen?: boolean;
  size?: number;
}> = ({ ext, isDir, isOpen, size = 14 }) => {
  if (isDir) return <IconFolder size={size} open={isOpen} />;

  let color = 'var(--fg-muted)';
  const e = (ext || '').toLowerCase();
  if (e === 'rs') color = '#d97706';
  else if (e === 'ts' || e === 'tsx') color = '#2563eb';
  else if (e === 'js' || e === 'jsx') color = '#ca8a04';
  else if (e === 'md' || e === 'markdown') color = '#0d9488';
  else if (e === 'json' || e === 'toml' || e === 'yaml' || e === 'yml') color = '#7c3aed';
  else if (e === 'css' || e === 'scss') color = '#db2777';
  else if (['png', 'jpg', 'jpeg', 'gif', 'webp', 'svg', 'ico'].includes(e)) color = '#15803d';

  return (
    <svg {...base(size)} style={{ color }}>
      <path d="M3.5 2.2h6l3 3v8.6a.9.9 0 0 1-.9.9H4.4a.9.9 0 0 1-.9-.9V2.2Z" />
      <path d="M9.5 2.2v3h3" />
    </svg>
  );
};

export const IconChevronRight: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg {...base(size, className)}>
    <path d="m6 3.5 4.5 4.5L6 12.5" />
  </svg>
);

export const IconChevronDown: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg {...base(size, className)}>
    <path d="m3.5 6 4.5 4.5L12.5 6" />
  </svg>
);

export const IconSearch: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...base(size, className)}>
    <circle cx="7" cy="7" r="4.5" />
    <path d="m10.5 10.5 3 3" />
  </svg>
);

export const IconTree: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...base(size, className)}>
    <path d="M3 3h10M3 8h6M3 13h8" />
  </svg>
);

export const IconNewFile: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...base(size, className)}>
    <path d="M3.5 2.2h5.5l3 3v8.6h-8.5V2.2Z" />
    <path d="M8 7.5v4M6 9.5h4" />
  </svg>
);

export const IconNewFolder: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...base(size, className)}>
    <path d="M2 4.2h4.2l1.3 1.4H14v7.6H2V4.2Z" />
    <path d="M8 7.6v3.6M6.2 9.4h3.6" />
  </svg>
);

export const IconRefresh: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...base(size, className)}>
    <path d="M13 8a5 5 0 1 1-1.3-3.4" />
    <path d="M13 2.8v2.7h-2.7" />
  </svg>
);

export const IconClose: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg {...base(size, className)}>
    <path d="m4 4 8 8M12 4l-8 8" />
  </svg>
);

export const IconSave: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...base(size, className)}>
    <path d="M3 2.5h8.2l1.8 1.8v9.2H3V2.5Z" />
    <path d="M5.2 2.5v3.5h5V2.5M5.2 13.5V9h5.6v4.5" />
  </svg>
);

export const IconEdit: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...base(size, className)}>
    <path d="m10.8 2.8 2.4 2.4-7.4 7.4-3.1.7.7-3.1 7.4-7.4Z" />
  </svg>
);

export const IconSplit: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...base(size, className)}>
    <rect x="2" y="2.5" width="12" height="11" rx="1.4" />
    <path d="M8 2.5v11" />
  </svg>
);

export const IconExplorer: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...base(size, className)}>
    <path d="M2 4.2h4.2l1.2 1.3H14v7.7H2V4.2Z" />
    <path d="M9.5 8.5h2.7v2.7M12.2 8.5 8.8 11.9" />
  </svg>
);

export const IconBranch: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...base(size, className)}>
    <circle cx="4.5" cy="3.5" r="1.5" />
    <circle cx="4.5" cy="12.5" r="1.5" />
    <circle cx="11.5" cy="5.5" r="1.5" />
    <path d="M4.5 5v6M11.5 7v1.2a2.5 2.5 0 0 1-2.5 2.5H4.5" />
  </svg>
);

export const IconSteps: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...base(size, className)}>
    <circle cx="4" cy="3.5" r="1.4" />
    <circle cx="4" cy="12.5" r="1.4" />
    <circle cx="12" cy="8" r="1.4" />
    <path d="M4 5v6M5.4 3.5h3.6a2 2 0 0 1 2 2v1" />
  </svg>
);

export const IconEye: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...base(size, className)}>
    <path d="M1.8 8s2.4-4 6.2-4 6.2 4 6.2 4-2.4 4-6.2 4-6.2-4-6.2-4Z" />
    <circle cx="8" cy="8" r="1.7" />
  </svg>
);

export const IconWrap: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...base(size, className)}>
    <path d="M2.5 4h11M2.5 8h8a2 2 0 1 1 0 4H8.5M10 10.5 8.5 12l1.5 1.5M2.5 12h3.5" />
  </svg>
);
