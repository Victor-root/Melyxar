/*
 * How to keep a graphics card awake on the host: what the summary points to
 * when a card is left to fall asleep, since Melyxar cannot change it itself.
 */

import { CommandBlock } from "../../components/command-block";
import { Modal } from "../../components/modal";
import { useSettings } from "../../settings";

export function CardAwake({
  name,
  address,
  onClose,
}: {
  name: string;
  address: string;
  onClose: () => void;
}) {
  const { t } = useSettings();
  const power = `/sys/bus/pci/devices/${address}/power/control`;
  return (
    <Modal title={t("card_awake.title", { name })} onClose={onClose}>
      <p className="settings-why">{t("card_awake.why")}</p>
      <h3 className="settings-heading">{t("card_awake.now_title")}</h3>
      <p className="settings-why">{t("card_awake.now_why")}</p>
      <CommandBlock text={`echo on > ${power}`} />
      <h3 className="settings-heading">{t("card_awake.always_title")}</h3>
      <p className="settings-why">{t("card_awake.always_why")}</p>
      <CommandBlock
        text={`echo 'ACTION=="add|bind", SUBSYSTEM=="pci", DRIVER=="amdgpu", ATTR{power/control}="on"' > /etc/udev/rules.d/90-amdgpu-stay-awake.rules\nudevadm control --reload`}
      />
      <h3 className="settings-heading">{t("card_awake.check_title")}</h3>
      <p className="settings-why">{t("card_awake.check_why")}</p>
      <CommandBlock text={`cat ${power}`} />
    </Modal>
  );
}
