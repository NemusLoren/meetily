import React from "react";
import Image from "next/image";
import { useRouter } from "next/navigation";

import { t } from '@/i18n';
interface LogoProps {
  isCollapsed: boolean;
}

/** Il logo riporta alla home (elenco dei pazienti). */
const Logo = React.forwardRef<HTMLButtonElement, LogoProps>(
  ({ isCollapsed }, ref) => {
    const router = useRouter();
    const size = isCollapsed ? 40 : 64;
    return (
      <button
        ref={ref}
        type="button"
        onClick={() => router.push('/')}
        className={`${isCollapsed ? '' : 'mx-auto '}mb-2 flex cursor-pointer items-center justify-center border-none bg-transparent p-0 transition-opacity hover:opacity-80 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring`}
        aria-label={t("Home")}
        title={t("Home")}
      >
        <Image src="/logo-collapsed.png" alt={t("Trascrivi Seduta")} width={size} height={size} className="object-contain" priority />
      </button>
    );
  },
);

Logo.displayName = "Logo";

export default Logo;
