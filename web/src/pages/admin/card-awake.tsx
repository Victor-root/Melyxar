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
      <div className="card-awake-steps">
        {[
          `echo 'ACTION=="add|bind", SUBSYSTEM=="pci", DRIVER=="amdgpu", ATTR{power/control}="on"' > /etc/udev/rules.d/90-amdgpu-stay-awake.rules`,
          "udevadm control --reload",
          `echo on > ${power}`,
          `cat ${power}`,
        ].map((command, index) => (
          <section key={command}>
            <h3 className="settings-heading">{t("card_awake.step", { number: index + 1 })}</h3>
            <p className="settings-why">{t(`card_awake.step_${index + 1}`)}</p>
            <CommandBlock text={command} />
          </section>
        ))}
      </div>
    </Modal>
  );
}
