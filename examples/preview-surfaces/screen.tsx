const preview = require("@hobel/preview");

export default {
  render() {
    const device = preview.device();
    const phone = preview.viewport() === "phone";
    return (
      <col key="project" w="full" pad={phone ? 16 : 32} gap={12}>
        <text key="title" size={phone ? 20 : 26} weight="semibold" wrap>
          Project setup
        </text>
        <text key="device" size={12} color="text-secondary">
          {`${preview.viewport()} · ${device.width} × ${device.height} @${device.scale}`}
        </text>
        <card key="tip" title={preview.token("copy.tip")} />
        <textInput key="name" label="Project name" placeholder="My app" />
        <textArea key="notes" label="Notes" placeholder="What should it do?" rows={3} />
        <button
          key="send"
          label="Send"
          variant="primary"
          onPress={async () => {
            const res = await preview.submit({ name: preview.fieldValue("name"), from: preview.viewport() });
            preview.notify(`Sent #${res.seq} from ${preview.viewport()}`);
          }}
        />
      </col>
    );
  },
};
