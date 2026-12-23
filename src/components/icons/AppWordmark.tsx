import { useTranslation } from "react-i18next";
import AppMark from "./AppMark";

/** The app mark beside its name, for the top bar and the welcome screen. */
const AppWordmark = ({
  className = "",
  nameClassName = "",
}: {
  className?: string;
  nameClassName?: string;
}) => {
  const { t } = useTranslation();
  return (
    <div className={`flex items-center gap-2.5 ${className}`}>
      <AppMark width={28} className="shrink-0" />
      <span
        className={`font-display text-[15px] font-semibold leading-tight ${nameClassName}`}
      >
        {t("appName")}
      </span>
    </div>
  );
};

export default AppWordmark;
