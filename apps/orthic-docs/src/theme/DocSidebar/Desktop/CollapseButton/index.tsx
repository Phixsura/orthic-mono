import React from 'react';
import clsx from 'clsx';
import {translate} from '@docusaurus/Translate';
import IconArrow from '@theme/Icon/Arrow';
import styles from './styles.module.css';

interface Props {
  onClick: React.MouseEventHandler;
  collapsed: boolean;
}

export default function CollapseButton({onClick, collapsed}: Props): JSX.Element {
  return (
    <button
      type="button"
      title={translate({
        id: 'theme.docs.sidebar.collapseButtonTitle',
        message: collapsed ? 'Expand sidebar' : 'Collapse sidebar',
        description: 'The title attribute for the collapse button',
      })}
      aria-label={translate({
        id: 'theme.docs.sidebar.collapseButtonAriaLabel',
        message: collapsed ? 'Expand sidebar' : 'Collapse sidebar',
        description: 'The aria-label for the collapse button',
      })}
      className={clsx(
        styles.collapseButton,
        collapsed && styles.collapsed,
      )}
      onClick={onClick}>
      <IconArrow className={styles.collapseIcon} />
    </button>
  );
}
