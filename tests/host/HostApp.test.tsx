import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { HostApp } from "../../src/host/HostApp";
vi.mock("../../src/components/deeplink/DeepLinkImportDialog",()=>({DeepLinkImportDialog:()=>null}));
vi.mock("../../src/components/system/LowDiskSpaceBanner",()=>({LowDiskSpaceBanner:()=>null}));
vi.mock("../../src/app/screens/CoreScreens",()=>({createCoreScreens:()=>[{id:"core:Suppliers",route:"Suppliers",access:{allowed:true},mount:"while-active",render:()=> <p>Plugin suppliers</p>}]}));
it("starts in Suppliers without desktop/SaaS extensions or a Web login gate",()=>{render(<HostApp/>);expect(screen.getByText("Plugin suppliers")).toBeInTheDocument();expect(screen.queryByRole("button",{name:"SaaS"})).not.toBeInTheDocument();expect(screen.queryByRole("button",{name:"Vibe"})).not.toBeInTheDocument();});

it("opens the plugin center from the host sidebar without a core registration", async () => {
  render(<HostApp />);
  fireEvent.click(screen.getByRole("button", { name: /^(插件|Plugins)$/ }));
  expect(await screen.findByRole("heading", { name: /^(插件中心|Plugin center)$/ })).toBeInTheDocument();
  expect(screen.getByRole("searchbox", { name: /^(搜索插件|Search plugins)$/ })).toBeInTheDocument();
});
