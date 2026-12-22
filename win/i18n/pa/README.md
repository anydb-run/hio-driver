[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio ਰানਟਾਈਮ ਦਾ Windows ਬੈਕਐਂਡ, MSVC ਟੂਲਚੇਨ ਲਈ, ਸਿੱਧਾ ਕੰਪਲੀਸ਼ਨ ਪੋਰਟ ਤੇ ਅਤੇ Windows 11 `IoRing` ਉੱਤੇ ਨੀਵੇਂ, ਸਿੰਗਲ-ਕੋਰ ਅਕਸੀਊਟਸ਼ਨ ਲੂਪ ਨੂੰ ਪ੍ਰੋਸੈਸਰ ਗਰੁੱਪ ਟੋਪੋਲੋਜੀ, ਕ੍ਰਾਸ-ਥ੍ਰੈਡ ਵੇਕਅੱਪ, TCP, UDP, Unix ਡੋਮੇਨ ਸੌਕਟ ਅਤੇ ਫਾਈਲ ਪ੍ਰਿਮਿਟਿਵ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।

Windows ਦਾ ਕੰਪਲੀਸ਼ਨ ਪੋਰਟ ਈਵੰਟ ਕਿਸਮ ਦਾ ਪੱਖ ਨਹੀਂ ਪਾਉਂਦਾ, ਇੱਕ ਵਾਰਤ ਦੌਰਾਨ ਕਈ ਕੰਪਲੀਸ਼ਨ ਰਿਕਾਰਡ ਇਕੱਠੇ ਹੋ ਸਕਦੇ ਹਨ। `hio_win` ਹਰ ਲੂਪ ਲਈ ਸੰਕਰਮਿਤਤਾ 1 ਵਾਲਾ приватਨ ਪੋਰਟ ਬਣਾਉਂਦਾ ਹੈ, ਸਬਮਿਸ਼ਨ, ਹਾਰਵੈਸਟ ਅਤੇ ਵੇਕਅੱਪ ਨੂੰ ਇੱਕੋ ਥ੍ਰੈਡ ਵਿੱਚ ਕੇਂਦ੍ਰਿਤ ਕਰਦਾ ਹੈ; ਜਦੋਂ ਲੌਜਿਕਲ ਪ੍ਰੋਸੈਸਰ 64 ਤੋਂ ਜ਼ਿਆਦਾ ਹੋਣ, ਤਾਂ ਅਫੀਨਿਟੀ ਨੂੰ ਪ੍ਰੋਸੈਸਰ ਗਰੁੱਪ ਦੁਆਰਾ ਕੋਡ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। ਫਾਈਲ ਲੇਅਰ Windows 11 ਉੱਤੇ `IoRing` ਦੇ ਕੰਪਲੀਸ਼ਨ ਈਵੰਟ `NtAssociateWaitCompletionPacket` ਰਾਹੀਂ ਉਸੇ ਪੋਰਟ ਵਿੱਚ ਜੋੜਦਾ ਹੈ, ਪੁਰਾਣੇ ਕਰਨਲ ਅਤੇ ਅਸਮਰੱਥ ਓਪਰੇਸ਼ਨ Overlapped ਉੱਤੇ ਵਾਪਸ ਹੋ ਜਾਂਦੇ ਹਨ।

## ਮੁੱਖ ਖਾਸੀਅਤਾਂ

- ਬਹੁ-ਪ੍ਰੋਸੈਸਰ ਗਰੁੱਪ: `WinTopo` `GetLogicalProcessorInformationEx` ਰਾਹੀਂ ਪ੍ਰੋਸੈਸਰ ਕੋਰ, NUMA ਨੋਡ ਅਤੇ ਗਰੁੱਪ ਅਫੀਨਿਟੀ ਪੜ੍ਹਦਾ ਹੈ, ਅਤੇ `GetProcessGroupAffinity` ਰਾਹੀਂ ਪ੍ਰਕਿਰਿਆ ਲਈ ਉਪਲੱਬਧ ਨਾ ਹੋਣ ਵਾਲੇ ਪ੍ਰੋਸੈਸਰ ਛਾਂਟਦਾ ਹੈ; CPU ਪਛਾਣ `ਗਰੁੱਪ_ਨੰਬਰ << 6 | ਗਰੁੱਪ_ਅੰਦਰ_ਬਿੱਟ` ਵਜੋਂ ਕੋਡ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਪਲੇਸ਼ਮੈਂਟ ਉਪਰੰਤ `SetThreadGroupAffinity` ਕਿੱਲਾਂਦਾ ਹੈ।
- ਜ਼ੀਰੋ-ਅਲਾਕੇਸ਼ਨ ਕੰਪਲੀਸ਼ਨ ਸਲੋਟ: ਹਰ ਪੇਂਡਿੰਗ ਓਪਰੇਸ਼ਨ ਇੱਕ 64-ਬਾਈਟ, ਕੈਸ਼-ਲਾਈਨ-ਆਲਾਈੰਡ ਸਲੋਟ ਆਕ੍ਰਮਦਾ ਹੈ, ਪਹਿਲੇ 32 ਬਾਈਟ 64-ਬਿੱਟ `OVERLAPPED` ਨੂੰ ਠੀਕ ਕਵਰ ਕਰਦੇ ਹਨ, ਕਰਨਲ ਵੱਲੋਂ ਵਾਪਸ ਆਉਣ ਵਾਲਾ ਪਤੇ ਸਲੋਟ ਦਾ ਪਤੇ ਹੀ ਹੁੰਦਾ ਹੈ; 4KB ਪੇਜ-ਬੇਸ ਕੈਸ਼ ਪਤੇ ਨੂੰ ਵਾਪਸ ਸਲੋਟ 'ਤੇ ਮੈਪ ਕਰਦਾ ਹੈ, ਬਾਹਰੀ ਜਾਂ ਪੁਰਾਣੇ ਪਤੇ ਨੂੰ ਬਿਨਾਂ ਡੇਰਿਫਰੈਂਸ ਕੀਤੇ ਸਿੱਧਾ ਸੌਟ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। ਇੱਕ `GetQueuedCompletionStatusEx` ਵਿੱਚ ਵੱਧ ਤੋਂ ਵੱਧ 256 ਰਿਕਾਰਡ ਇਕੱਠੇ ਹੋ ਸਕਦੇ ਹਨ।
- ਕੋਈ ਸਿਸਟਮ ਕਾਲ ਨਹੀਂ ਵੇਕਅੱਪ: `WinWake` ਚੱਲ ਰਿਹਾ, ਸੂਚਿਤ, ਆਈਡਲ—ਤਿੰਨ ਅਵਸਥਾਵਾਂ ਵਾਲਾ ਸਾਂਝਾ ਫਲੈਗ ਰਾਹੀਂ ਬੇਂਟਰ ਅਤੇ ਟਾਰਗੇਟ ਲੂਪ ਨੂੰ ਸਾਂਝਾ ਕਰਦਾ ਹੈ; ਟਾਰਗੇਟ ਲੂਪ ਚੱਲ ਰਿਹਾ ਹੋਵੇ ਜਾਂ ਪਹਿਲਾਂ ਹੀ ਪੇਂਡਿੰਗ ਸੂਚਨਾ ਹੋਵੇ ਤਾਂ ਸਿਰਫ਼ ਐਟੋਮਿਕ ਫਲੈਗ ਬਦਲਦਾ ਹੈ, ਸਿਰਫ਼ ਟਾਰਗੇਟ ਆਈਡਲ ਵਿੱਚ ਪਹੁੰਚਿਆ ਹੋਵੇ ਤਾਂ ਹੀ `PostQueuedCompletionStatus` ਰਾਹੀਂ ਵੇਕਅੱਪ ਰਿਕਾਰਡ ਪੇਸ਼ ਕਰਦਾ ਹੈ।
- ਵਿਸਥਾਰਿਤ ਪੋਂਟਰ ਡਿਲੇ-ਰੈਜ਼ੋਲਿਊਸ਼ਨ: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` ਸਾਰੇ ਹੀ ਪਤੇ ਪਰਿਵਾਰ ਦੇ ਹਿਸਾਬ ਨਾਲ ਹਰ ਲੂਪ ਅੰਦਰ ਇੱਕ ਵਾਰ ਪੁੱਛੇ ਜਾਂਦੇ ਅਤੇ ਨਤੀਜੇ ਕੈਸ਼ ਕੀਤੇ ਜਾਂਦੇ ਹਨ, ਫੈਲੂਰ ਵੀ ਕੈਸ਼ ਹੁੰਦਾ ਹੈ। ਸ਼ੁਰੂਆਤ ਵਿੱਚ `XP1_IFS_HANDLES` ਰਾਹੀਂ ਹਰ ਪਤੇ ਪਰਿਵਾਰ ਦੀ ਜਾਂਚ ਕੀਤੀ ਜਾਂਦੀ ਹੈ, ਸਮਰੱਥਤਾ ਉਪਰੰਤ `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` ਅਤੇ `FILE_SKIP_SET_EVENT_ON_HANDLE` ਸੈੱਟ ਕੀਤੇ ਜਾਂਦੇ ਹਨ, ਸਿੰਕਰਨ ਕੰਪਲੀਸ਼ਨ ਤੋਂ ਬਾਅਦ ਰਿਕਾਰਡ ਪੇਸ਼ ਨਹੀਂ ਕੀਤਾ ਜਾਂਦਾ।
- ਮੈਨੇਜਡ ਰਿਸਿਵ: `tcp_recv_managed` ਪਹਿਲਾਂ ਜ਼ੀਰੋ-ਬਾਈਟ `WSARecv` ਰਾਹੀਂ ਪੜ੍ਹਨ-ਉਪਲੱਬਧ ਹੋਣ ਦਾ ਇੰਤਜ਼ਾਰ ਕਰਦਾ ਹੈ, ਬੁਫਰ ਨਹੀਂ ਆਕ੍ਰਮਦਾ; ਫਿਰ `FIONREAD` ਰਾਹੀਂ ਪੜ੍ਹੀ ਜਾ ਸਕਣ ਵਾਲੇ ਬਾਈਟਾਂ ਦੀ ਗਿਣਤੀ ਲੈਂਦਾ ਹੈ, ਸੁਝਾਅ ਮੁਤਾਬਕ ਸਭ ਤੋਂ ਨੇੜਲਾ ਸਾਈਜ਼ ਕਲਾਸ ਊਏ ਕਰਦਾ ਹੈ, ਅਤੇ ਫਿਰ ਇੱਕ ਵਾਰ ਵਿੱਚ ਪੜ੍ਹ ਲੈਂਦਾ ਹੈ।
- UDP ਸੈਗਮੈਂਟੇਸ਼ਨ ਅਤੇ ਕੋਲੈਸ਼ਨ: `UDP_SEND_MSG_SIZE` ਸੈਂਡ-ਸਾਈਡ ਸੈਗਮੈਂਟੇਸ਼ਨ (USO) ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ, ਇੱਕ ਵਾਰੀ ਵਿੱਚ ਵੱਧ ਤੋਂ ਵੱਧ 512 ਸੈਗਮੈਂਟ, IPv4 ਲੋਡ ਉੱਪਰੀ ਸੀਮਾ 65507 ਬਾਈਟ, IPv6 65487 ਬਾਈਟ; `UDP_RECV_MAX_COALESCED_SIZE` ਰਿਸਿਵ-ਸਾਈਡ ਕੋਲੈਸ਼ਨ (URO) ਚਾਲੂ ਕਰਦਾ ਹੈ, `UDP_COALESCED_INFO` ਅਤੇ ਟ੍ਰਾਫਿਕ ਕਲਾਸ `WSAMSG` ਕੰਟਰੋਲ ਬੁਫਰ ਤੋਂ ਬਾਉਂਡਰੀ-ਵੈਲੀਡੇਸ਼ਨ ਨਾਲ ਡੀ-ਕੋਡ ਕੀਤੇ ਜਾਂਦੇ ਹਨ। ਸੌਕਟ ਅਦੋਪਸ਼ਨ ਉਪਰੰਤ `SIO_UDP_CONNRESET` ਰਾਹੀਂ ICMP ਪੋਰਟ-ਅਨਰਿਚੇਬਲ ਖੁਰਾਕ ਰਿਪੋਰਟਿੰਗ ਬੰਦ ਕੀਤੀ ਜਾਂਦੀ ਹੈ।
- Unix ਡੋਮੇਨ ਸੌਕਟ: Windows 10 ਤੋਂ ਬਾਅਦ ਦੇ `AF_UNIX` ਸਟ੍ਰੀਮਿੰਗ ਸੌਕਟ, ਪਾਥ UTF-8 ਇੰਕੋਡਿੰਗ ਨਾਲ ਅਤੇ NUL-ਅਖੀਰੀ ਹੁੰਦੇ ਹਨ, ਖਾਲੀ ਪਾਥ, ਐਬਸਟਰੈਕਟ ਨਾਮ, ਅੰਦਰੂਨੀ NUL ਅਤੇ ਬਹੁਤ ਲੰਬੇ ਪਾਥਾਂ ਦਾ ਇਨਕਾਰ ਕੀਤਾ ਜਾਂਦਾ ਹੈ; ਕਲਾਈਂਟ ਜੋੜਨ ਤੋਂ ਪਹਿਲਾਂ ਤਿੰਨ-ਬਾਈਟ ਖਾਲੀ ਪਤੇ ਬਾਈਂਡ ਕਰਦਾ ਹੈ। `WSAEADDRINUSE` ਉਪਰੰਤ ਸਿਰਫ਼ ਉਹ ਪੁਰਾਣਾ ਸੌਕਟ ਫਾਈਲ ਹੀ ਮਿਟਾਈ ਜਾਂਦੀ ਹੈ ਜੋ ਅਜੇ ਵੀ ਰਿ-ਅਨਾਲਾਈਜ਼ਿੰਗ ਪੁਆਇੰਟ ਹੋਵੇ ਅਤੇ ਪ੍ਰੋਬ ਕਨੈਕਸ਼ਨ `WSAECONNREFUSED` ਵਾਪਸ ਕਰੇ।
- ਫਾਈਲ ਅਤੇ ਡਾਇਰੈਕਟਰੀ ਪ੍ਰਿਮਿਟਿਵ: Windows 11 ਦਾ `IoRing` ਪੌਜ਼ਿਸ਼ਨ-ਅਧਾਰਿਤ ਪੜ੍ਹਨ-ਲਿਖਣ ਅਤੇ ਫਲੈਸ਼ ਸੰਭਾਲਦਾ ਹੈ, ਐਪੈਂਡ-ਲਿਖਣ, ਮੈਟਾਡਾਟਾ ਓਪਰੇਸ਼ਨ ਅਤੇ ਪੁਰਾਣੇ ਕਰਨਲ Overlapped ਰਾਹੀਂ ਜਾਂਦੇ ਹਨ; ਓਪਨ-ਟਾਈਮਆਊਟ ਪਾਥ, ਲੰਬਾਈ ਬਦਲਣ, ਡਾਇਰੈਕਟਰੀ ਇਨਾਮਰੇਸ਼ਨ ਵਰਗੇ ਬਲਾਕਿੰਗ ਕਾਲ ਪਹਿਲੀ ਵਾਰ ਵਰਤੋਂ ਉਪਰੰਤ ਸ਼ੁਰੂ ਹੋਣ ਵਾਲੇ ਸਿੰਗਲ-ਥ੍ਰੈਡ `FsOffload` ਨੂੰ ਸੌਂਪੇ ਜਾਂਦੇ ਹਨ। `TransmitFile` ਫਾਈਲ ਰੇਂਜ ਨੂੰ ਸੌਕਟ ਵਿੱਚ ਭੇਜਦਾ ਹੈ, ਇੱਕ ਵਾਰੀ ਸੀਮਾ 0x7FFF_FFFE ਬਾਈਟ।

## ਫੀਚਰ ਗੇਟਿੰਗ

| ਫੀਚਰ ਨਾਮ     | ਸਾਂਭਾ-ਚਾਲੂ | ਨਵੀਂ ਯੋਗਿਕਤਾ                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| ਡੀਫ਼ਾਲਟ ਖਾਲੀ ਫੀਚਰ | ਕੋਈ ਨਹੀਂ       | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | ਕੋਈ ਨਹੀਂ       | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` ਅਮਲ                              |
| `tcp`      | `net`    | `TcpDriver` ਅਮਲ, `AcceptEx`/`ConnectEx` ਜੋੜ, ਵੈਕਟਰ ਸੈਂਡ/ਰਿਸਿਵ, ਮੈਨੇਜਡ ਰਿਸਿਵ                                |
| `udp`      | `net`    | `UdpDriver` ਅਮਲ, 64-ਪੈਕੇਟ ਬੈਚ ਸੈਂਡ/ਰਿਸਿਵ, USO/URO, ECN                                             |
| `uds`      | `net`    | `UdsDriver` ਅਮਲ, `AF_UNIX` ਪਾਥ ਇੰਕੋਡਿੰਗ ਅਤੇ ਪੁਰਾਣੇ ਪਾਥ ਰੀਕਲੈਮ                                        |
| `fs`       | ਕੋਈ ਨਹੀਂ       | `WinFile`, `IoRingSummary`, `FsDriver` ਅਮਲ, `IoRing` ਖੋਜ ਅਤੇ `FsOffload`                             |
| `signal`   | ਕੋਈ ਨਹੀਂ       | `WinSignal`, `SignalDriver` ਅਮਲ, `simulate_ctrl_event`                                              |

`fs` ਅਤੇ `tcp` ਦੋਵੇਂ ਚਾਲੂ ਹੋਣ ਉਪਰੰਤ, `WinDriver` ਵਾਢਾ ਨਾਲ `SendFileDriver` ਅਮਲ ਕਰਦਾ ਹੈ, ਅਤੇ `send_file_handle` ਤੇ `send_file_raw` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ, ਜੋ `TransmitFile` ਰਾਹੀਂ ਫਾਈਲ ਤੋਂ ਸੌਕਟ ਤੱਕ ਟ੍ਰਾਂਸਫਰ ਪੂਰਾ ਕਰਦਾ ਹੈ।

## ਫਾਈਲ ਲੇਆਉਟ

- `src/lib.rs`: ਮਾਡਿਊਲ ਆਯੋਜਨ, ਫੀਚਰ ਗੇਟਿੰਗ ਅਤੇ ਕ੍ਰੇਟ ਰੂਟ ਸਰੋਤ-ਐਕਸਪੋਰਟ।
- `src/error.rs`: `WinError` ਅਤੇ `io::Error` ਨਾਲ ਕਨਵਰਜ਼ਨ।
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, ਸਲੋਟ-ਟੇਬਲ, ਪੇਜ-ਪਤੇ ਕੈਸ਼ ਅਤੇ ਕੰਪਲੀਸ਼ਨ ਪੋਰਟ ਹਾਰਵੈਸਟਿੰਗ।
- `src/topo.rs`: `WinTopo`, ਪ੍ਰੋਸੈਸਰ-ਗਰੁੱਪ ਅਤੇ NUMA ਖੋਜ, `WinClock`, `mono_now_ns`।
- `src/wake.rs`: ਤਿੰਨ-ਅਵਸਥਾ ਵੇਕ-ਫਲੈਗ ਅਤੇ `PostQueuedCompletionStatus` ਵੇਕਅੱਪ, `WinWake` ਦਾ ਅਮਲ।
- `src/ioring.rs`: `IoRing` ਡਾਇਨਾਮਿਕ ਲੋਡਿੰਗ, `IoRingBridge`, `IoRingSummary` ਅਤੇ ਵੇਟ-ਕੰਪਲੀਸ਼ਨ-ਪੈਕਟ ਐਸੋਸੀਏਸ਼ਨ।
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock ਵਿਸਥਾਰ ਕੈਸ਼ ਅਤੇ ਪਤੇ ਇੰਕੋਡਿੰਗ।
- `src/tcp.rs`: `TcpDriver` ਅਮਲ, `AcceptEx`/`ConnectEx`, ਵੈਕਟਰ ਸੈਂਡ/ਰਿਸਿਵ, ਮੈਨੇਜਡ ਰਿਸਿਵ ਅਤੇ `TransmitFile`।
- `src/udp.rs`: `UdpDriver` ਅਮਲ, ਬੈਚ ਸੈਂਡ/ਰਿਸਿਵ, USO/URO ਕੰਟਰੋਲ ਮੈਸੇਜ ਅਤੇ ਪੈਕੇਟ-ਦਰ-ਪੈਕੇਟ ਫਾਲਬੈਕ।
- `src/uds.rs`: `UdsDriver` ਅਮਲ, ਲੋਕਲ ਪਤੇ ਇੰਕੋਡਿੰਗ ਅਤੇ ਪੁਰਾਣੇ ਪਾਥ ਰੀਕਲੈਮ।
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` ਅਤੇ Overlapped ਫਾਈਲ ਪ੍ਰਿਮਿਟਿਵ।
- `src/signal.rs`: ਕੰਸੋਲ ਈਵੰਟ ਸਕ੍ਰਾਬਸ਼ੰਪਸ਼ਨ ਅਤੇ `WinSignal`।
- `examples/wake_cancel.rs`: ਕ੍ਰਾਸ-ਥ੍ਰੈਡ ਵੇਕਅੱਪ, ਔਗਸ਼ੈਂਡ੍ਰੇਨ, ਸਟੇਸ਼ਡ ਸਬਮਿਸ਼ਨ ਅਤੇ ਆਈਡਲ ਰੀਕਲੈਮ ਪੇਸ਼ਕਾਰ।

## ਵਰਤੋਂ ਅਤੇ ਇੰਟਰਫੇਸ

ਹੇਠਾਂ ਦਿੱਤਾ ਪੂਰਾ ਚੱਲਣ-ਯੋਗ ਉਦਾਹਰਨ `examples/wake_cancel.rs` ਦੇ ਸਮਾਨ ਹੈ:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one Windows loop.

#[cfg(target_os = "windows")]
use std::io;

#[cfg(target_os = "windows")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};
  use hio_win::{AuxDrain, WinClock, WinPlatform, WinTopo, mono_now_ns};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = WinPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Windows addresses at most 64 CPUs per processor group, so placement uses
    // the group-aware affinity the topology encoded into the CPU identifier.
    WinTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = WinPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = WinClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel record, so the sender keeps
    // ringing until one wake record was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake record must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // No operation is staged for the kernel, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation returns every slot and abandoned payload.
    driver.reclaim_idle();
    assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
    assert_eq!(driver.orphan_cnt(), 0, "no abandoned future may remain");
    Ok(())
  }
}

#[cfg(target_os = "windows")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
```

### ਮੁੱਢਲਾ ਡ੍ਰਾਈਵਰ ਅਤੇ ਕ੍ਰਾਸ-ਥ੍ਰੈਡ ਵੇਕਅੱਪ

- `WinPlatform` `Platform` ਅਮਲ ਕਰਦਾ ਹੈ, `probe_topo` `WinTopo` ਵਾਪਸ ਕਰਦਾ ਹੈ, `new_driver` ਮੌਜੂਦਾ ਥ੍ਰੈਡ ਨਾਲ ਜੁੜਿਆ `Rc<WinDriver>` ਅਤੇ ਕ੍ਰਾਸ-ਥ੍ਰੈਡ ਪਾਸ ਕੀਤਾ ਜਾ ਸਕਣ ਵਾਲਾ `WinWake` ਬਣਾਉਂਦਾ ਹੈ; `WinDriver::new` ਸਮਾਨ ਤੌਰ 'ਤੇ ਵਰਤਣਯੋਗ ਹੈ।
- `WinDriver` `IoDriver` ਅਮਲ ਕਰਦਾ ਹੈ: `flush_submit` ਪਹਿਲਾਂ ਔਗਸ਼ੈਂਡ੍ਰੇਨ ਅਤੇ ਸਿਗਨਲ ਡਿਸਪੈਚ ਖਾਲੀ ਕਰਦਾ ਹੈ, `fs` ਚਾਲੂ ਹੋਵੇ ਤਾਂ ਰਿੰਗ-ਕੂੰਅ ਫਲਸ਼ ਕਰਦਾ ਹੈ; `submit_wait(None)` ਕੰਪਲੀਸ਼ਨ, ਵੇਕਅੱਪ ਜਾਂ ਸਿਗਨਲ ਤੱਕ ਇੰਤਜ਼ਾਰ ਕਰਦਾ ਹੈ, `Some(d)` ਇੰਤਜ਼ਾਰ ਸਮਾਂ ਸੀਮਿਤ ਕਰਦਾ ਹੈ, ਜ਼ੀਰੋ ਸਮੇਂ ਉੱਤੇ ਸਿਰਫ਼ ਇੱਕ ਗੈਰ-ਬਲਾਕਿੰਗ ਹਾਰਵੈਸਟ ਕੀਤਾ ਜਾਂਦਾ ਹੈ; `reclaim_idle` ਆਈਡਲ ਸਲੋਟ-ਪੇਜ, ਔਰਫਨ ਲੋਡ ਅਤੇ ਮੈਡੇ ਅਸਲ-ਹੁਕ ਸੌਟ ਕਰਦਾ ਹੈ; ਇਸ ਤੋਂ ਇਲਾਵਾ `has_dirty_reclaim`, `raw_poll_handle` ਅਤੇ `local_wake` ਵੀ ਪ੍ਰਦਾਨ ਹੁੰਦੇ ਹਨ।
- `WinDriver` ਵਿੱਚ ਆਪਣੇ-ਆਪ `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` ਅਤੇ `nop_with_buf` ਹੁੰਦੇ ਹਨ; `net` ਚਾਲੂ ਹੋਣ ਉਪਰੰਤ `wsa_ext_query_cnt` ਵੀ ਪ੍ਰਦਾਨ ਹੁੰਦਾ ਹੈ।
- `AuxDrain::drain` ਮੌਜੂਦਾ ਗੁਆਚੇ ਆਇਤਮਾਂ ਦੀ ਗਿਣਤੀ ਵਾਪਸ ਕਰਦਾ ਹੈ। `submit_wait` ਕਰਨਲ ਵਿੱਚ ਜਾਣ ਤੋਂ ਪਹਿਲਾਂ ਅਤੇ ਵਾਪਸੀ ਤੋਂ ਬਾਅਦ ਹਰ ਵਾਰ ਰਜਿਸਟਰਡ ਚੋਣਾਂ ਨੂੰ ਇੱਕ ਵਾਰ ਖਾਲੀ ਕਰਦਾ ਹੈ, ਇਸ ਲਈ ਕੋਰ ਥ੍ਰੈਡ ਵੱਲੋਂ ਠੋਕੀਆਂ ਆਇਤਮਾਂ ਨੂੰ ਟਾਈਮਰ ਦਾ ਇੰਤਜ਼ਾਰ ਨਹੀਂ ਕਰਨਾ ਪੈਂਦਾ, ਹੋਰ ਥ੍ਰੈਡਾਂ ਵੱਲੋਂ ਠੋਕੀਆਂ ਆਇਤਮਾਂ ਵੇਕਅੱਪ ਨਾਲ ਇਕੱਠੇ ਪਹੁੰਚਦੀਆਂ ਹਨ।
- `WinWake` `RemoteWake` ਅਮਲ ਕਰਦਾ ਹੈ, `wake` ਕਿਸੇ ਵੀ ਥ੍ਰੈਡ ਤੋਂ ਕੱਲਦਾ ਹੈ। ਹੈਂਡਲ ਬੰਦ ਹੋਣ ਤੋਂ ਬਾਅਦ ਕਾਲ ਖਾਹੀ ਕੰਮ ਬਣ ਜਾਂਦਾ ਹੈ; ਟਾਰਗੇਟ ਲੂਪ ਚੱਲ ਰਿਹਾ ਹੋਵੇ ਜਾਂ ਪਹਿਲਾਂ ਹੀ ਪੇਂਡਿੰਗ ਸੂਚਨਾ ਹੋਵੇ ਤਾਂ ਸਿਰਫ਼ ਸਾਂਝਾ ਫਲੈਗ ਬਦਲਦਾ ਹੈ, ਟਾਰਗੇਟ ਆਈਡਲ ਹੋਵੇ ਤਾਂ ਹੀ ਵੇਕਅੱਪ ਰਿਕਾਰਡ ਪੇਸ਼ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। `post_cnt` ਉਹਨਾਂ ਪੇਸ਼ ਕਰਨ ਦੀ ਗਿਣਤੀ ਰੱਖਦਾ ਹੈ ਜੋ ਅਸਲ ਵਿੱਚ ਕਰਨਲ ਵਿੱਚ ਪਹੁੰਚੀਆਂ।

### ਟੋਪੋਲੋਜੀ ਖੋਜ ਅਤੇ ਘੜੀ

- `WinTopo` `Topology` ਅਮਲ ਕਰਦਾ ਹੈ, ਪ੍ਰੋਸੈਸਰ ਕੋਰ, NUMA ਨੋਡ ਅਤੇ ਪ੍ਰੋਸੈਸਰ ਗਰੁੱਪ ਪੜ੍ਹਦਾ ਹੈ, ਪ੍ਰਕਿਰਿਆ-ਉਪਲੱਬਧ ਗਰੁੱਪਾਂ ਨਾਲ ਛਾਂਟਦਾ ਹੈ, ਅਤੇ ਨੋਡ, ਫਿਜ਼ਿਕਲ ਕੋਰ, ਨੰਬਰਿੰਗ ਦੇ ਆਧਾਰ 'ਤੇ `allowed_cpu_li` ਨੂੰ ਕ੍ਰਮਬੱਧ ਕਰਦਾ ਹੈ। `pin_current` ਗਰੁੱਪ-ਅਫੀਨਿਟੀ ਰਾਹੀਂ ਮੌਜੂਦਾ ਥ੍ਰੈਡ ਨੂੰ ਬਾਈਂਡ ਕਰਦਾ ਹੈ, `pin_verify` ਗਰੁੱਪ-ਨੰਬਰ ਅਤੇ ਮਾਸਕ ਵਾਪਸ ਪੜ੍ਹਕੇ ਜਾਂਚਦਾ ਹੈ।
- `WinClock` `Clock` ਅਮਲ ਕਰਦਾ ਹੈ, `now_ns` ਅਤੇ `mono_now_ns` ਦੋਵੇਂ ਪਰਫਾਰਮੈਂਸ ਕਾਊਂਟਰ ਪੜ੍ਹਦੇ ਹਨ; ਫ੍ਰੀਕੁਐਂਸੀ ਸਿਰਫ਼ ਪਹਿਲੀ ਪੁੱਛਗਿੱਛ ਉਪਰੰਤ ਪੜ੍ਹੀ ਅਤੇ ਕੈਸ਼ ਕੀਤੀ ਜਾਂਦੀ ਹੈ, ਕਨਵਰਜ਼ਨ ਲਈ 128-ਬਿੱਟ ਇੰਟਰਮੀਡੀਏਟ ਵੇਲਿਊ ਵਰਤੀ ਜਾਂਦੀ ਹੈ ਤਕੇ ਓਵਰਫਲੋ ਟਾਲਿਆ ਜਾ ਸਕੇ।
- `platform` ਮਾਡਿਊਲ ਸਿਰਫ਼ Windows ਬਿਲਡ ਵਿੱਚ ਹੀ ਮੌਜੂਦ ਹੈ, `IS_NATIVE` ਹਮੇਸ਼ਾ ਸੱਚ ਹੈ।

### ਜਨਰਲ ਸੌਕਟ ਅਤੇ ਬੁਫਰ

`net` ਫੀਚਰ ਚਾਲੂ ਹੋਣਾ ਲਾਜ਼ਮੀ ਹੈ।

- `UnboundSock` ਉਹਨਾਂ ਡਿਸਕ੍ਰਿਪਟਰਾਂ ਦਾ ਐਂਕੈਪਸੂਲ ਕਰਦਾ ਹੈ ਜੋ ਅਜੇ ਕੋਈ ਲੂਪ ਨਾਲ ਜੁੜੇ ਨਹੀਂ, `AsRawSocket` ਅਤੇ `AsSocket` ਅਮਲ ਕਰਦਾ ਹੈ, `domain`, `sock_type` ਰਾਹੀਂ ਪ੍ਰੋਟੋਕੋਲ-ਪਰਿਵਾਰ ਅਤੇ ਕਿਸਮ ਦੇਖੀ ਜਾ ਸਕਦੀ ਹੈ, ਅਤੇ ਕ੍ਰਾਸ-ਥ੍ਰੈਡ ਮੁੱਲ-ਅਧਾਰਿਤ ਮਾਈਗ੍ਰੇਸ਼ਨ ਸੰਭਵ ਹੈ।
- `WinSock` ਉਹ ਸੌਕਟ ਹੈ ਜੋ ਲੂਪ ਵੱਲੋਂ ਅਦੋਪਟ ਕੀਤਾ ਜਾ ਚੁੱਕਿਆ ਹੈ, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` ਅਤੇ `is_bound` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ, `AsRawSocket` ਅਮਲ ਕਰਦਾ ਹੈ; `tcp` ਚਾਲੂ ਹੋਣ ਉਪਰੰਤ ਵਾਢਾ ਨਾਲ `AsKtlsFd` ਅਮਲ ਕਰਦਾ ਹੈ। ਡਿਸਟ੍ਰਕਸ਼ਨ ਉਪਰੰਤ ਪਹਿਲਾਂ ਉਸ ਹੈਂਡਲ ਦੀਆਂ ਸਾਰੀਆਂ ਪੇਂਡਿੰਗ ਓਪਰੇਸ਼ਨਾਂ ਰੱਦ ਕੀਤੀਆਂ ਜਾਂਦੀਆਂ ਹਨ, ਫਿਰ ਡਿਸਕ੍ਰਿਪਟਰ ਬੰਦ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ਅਤੇ `mapped_byte_cnt` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ, ਅਤੇ `Deref<[u8]>` ਤੇ `AsRef<[u8]>` ਅਮਲ ਕਰਦਾ ਹੈ।
- `WinDriver` `NetDriver` ਅਮਲ ਕਰਦਾ ਹੈ, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ਅਤੇ `sock_close` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ। ਸਾਰੇ ਸੌਕਟ ਓਵਰਲੈਪਿੰਗ, ਗੈਰ-ਇਨਹੈਰਿਟਸ਼ਨ ਮੋਡ ਵਿੱਚ ਖੋਲ੍ਹੇ ਜਾਂਦੇ ਅਤੇ ਗੈਰ-ਬਲਾਕਿੰਗ ਸੈੱਟ ਕੀਤੇ ਜਾਂਦੇ ਹਨ; ਅਦੋਪਸ਼ਨ ਉਪਰੰਤ ਮੌਜੂਦਾ ਲੂਪ ਪੋਰਟ ਨਾਲ ਬਾਈਂਡ ਕੀਤੇ ਜਾਂਦੇ ਹਨ, ਅਤੇ `SockCfg` ਮੁਤਾਬਕ ਪਤੇ-ਰੀਯੂਜ਼, `TCP_NODELAY`, ਸੈਂਡ/ਰਿਸਿਵ ਬੁਫਰ ਅਤੇ `IPV6_V6ONLY` ਲਾਗੂ ਕੀਤੇ ਜਾਂਦੇ ਹਨ।

### TCP ਟ੍ਰਾਂਸਫਰ

- `tcp` ਫੀਚਰ ਚਾਲੂ ਹੋਣ ਉਪਰੰਤ, `WinDriver` `TcpDriver` ਅਮਲ ਕਰਦਾ ਹੈ: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ਅਤੇ `tcp_shutdown`।
- `tcp_accept_unbound` `AcceptEx` ਰਾਹੀਂ ਰਿਸਿਵ ਕਰਦਾ ਹੈ, ਨਵਾਂ ਡਿਸਕ੍ਰਿਪਟਰ ਪੋਰਟ ਬਾਹਰ ਖੋਲ੍ਹਿਆ ਜਾਂਦਾ ਹੈ, ਪਹਿਲਾਂ ਹੋਰ ਕੋਰ 'ਤੇ ਮਾਈਗ੍ਰੇਟ ਕਰਕੇ ਫਿਰ ਅਦੋਪਟ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ; `tcp_connect` ਅਤੇ `tcp_connect_with` `ConnectEx` ਰਾਹੀਂ ਜੋੜ ਬਣਾਉਂਦੇ ਹਨ, ਪਿੱਛਲਾ ਪਹਿਲਾ ਪੈਕੇਟ ਹੈਂਡਸ਼ੇਕ ਨਾਲ ਇਕੱਠਾ ਭੇਜਦਾ ਹੈ।
- ਵੈਕਟਰ ਸੈਂਡ/ਰਿਸਿਵ 16 ਇਨਲਾਈਨ `WSABUF` ਤੱਕ ਸੀਮਿਤ ਹੈ, ਉਸ ਤੋਂ ਵੱਧ ਹੋਣ ਉਪਰੰਤ ਹੀਪ 'ਤੇ ਲਿਜਾ ਜਾਂਦਾ ਹੈ; `tcp_send_zc` ਅਤੇ `tcp_send` ਇੱਕੋ ਹਨ, ਓਵਰਲੈਪਿੰਗ ਸੈਂਡ ਆਪ ਹੀ ਕਾਲਰ ਬੁਫਰ ਦੀ ਕਾਪੀ ਨਹੀਂ ਕਰਦਾ।
- `tcp_recv_managed` ਜ਼ੀਰੋ-ਬਾਈਟ `WSARecv` ਰਾਹੀਂ ਪੜ੍ਹਨ-ਉਪਲੱਬਧ ਹੋਣ ਦਾ ਇੰਤਜ਼ਾਰ ਕਰਦਾ ਹੈ, `FIONREAD` ਪੜ੍ਹਣ ਬਾਅਦ ਸੁਝਾਅ ਮੁਤਾਬਕ ਸਭ ਤੋਂ ਛੋਟੀ ਸਾਈਜ਼ ਦਾ ਪੂਲ-ਬਲਾਕ ਊਏ ਕਰਦਾ ਹੈ; ਜੇ ਡਾਟਾ ਹੋਰ ਰੀਡਰ ਵੱਲੋਂ ਲੈ ਲਿਆ ਜਾਵੇ ਤਾਂ ਪੂਲ-ਬਲਾਕ ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ ਅਤੇ ਫਿਰ ਇੰਤਜ਼ਾਰ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- `fs` ਅਤੇ `tcp` ਦੋਵੇਂ ਚਾਲੂ ਹੋਣ ਉਪਰੰਤ, `WinDriver::send_file_handle` ਅਤੇ `SendFileDriver::send_file_raw` `TransmitFile` ਰਾਹੀਂ ਚੰਗ-ਛੁੰਗ ਟ੍ਰਾਂਸਫਰ ਕਰਦੇ ਹਨ, ਇੱਕ ਚੰਗ ਸੀਮਾ 0x7FFF_FFFE ਬਾਈਟ; ਫਾਈਲ ਅੱਗੇ ਹੀ ਖਤਮ ਹੋਵੇ ਤਾਂ ਭੇਜੇ ਗਏ ਬਾਈਟਾਂ ਦੀ ਗਿਣਤੀ ਵਾਪਸ ਕੀਤੀ ਜਾਂਦੀ ਹੈ।

### UDP ਬੈਚ ਪ੍ਰੋਸੈਸਿੰਗ ਅਤੇ ਸੈਗਮੈਂਟੇਸ਼ਨ

`udp` ਫੀਚਰ ਚਾਲੂ ਹੋਣਾ ਲਾਜ਼ਮੀ ਹੈ।

- `WinDriver` `UdpDriver` ਅਮਲ ਕਰਦਾ ਹੈ, ਜਿਸ ਵਿੱਚ ਸਿੰਕਰਨ ਕਾਨਫ਼ਿਗਰੇਸ਼ਨ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ਐ-ਸਿੰਕ ਸਿੰਗਲ-ਪੈਕੇਟ ਅਤੇ ਬੈਚ ਸੈਂਡ/ਰਿਸਿਵ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ਅਤੇ ਗੈਰ-ਬਲਾਕਿੰਗ ਫ਼ਾਸਟ-ਪਾਥ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) ਸ਼ਾਮਲ ਹੈ।
- ਇੱਕ ਬੈਚ ਦੀ ਸੀਮਾ 64 ਡੈਟਾਗ੍ਰਾਮ ਹੈ, ਸੈਗਮੈਂਟਿਡ ਸੈਂਡ ਵੱਧ ਤੋਂ ਵੱਧ 512 ਸੈਗਮੈਂਟ। `gso_max_seg` `UDP_SEND_MSG_SIZE` ਪੜ੍ਹਕੇ ਚੈੱਕ ਕਰਦਾ ਹੈ ਕਿ ਪ੍ਰੋਵਾਈਡਰ USO ਸਮਰੱਥ ਹੈ ਜਾਂ ਨਹੀਂ, ਸਮਰੱਥ ਹੋਵੇ ਤਾਂ ਪੂਰਾ ਲੋਡ ਬਜਟ ਵਾਪਸ ਕਰਦਾ ਹੈ, ਨਹੀਂ ਹੋਵੇ ਤਾਂ 1; ਸੈਗਮੈਂਟੇਸ਼ਨ ਅਸਮਰੱਥ ਜਾਂ ਸੀਮਾ-ਓਵਰ ਖੁਰਾਕ ਆਪਣੇ-ਆਪ ਪੈਕੇਟ-ਦਰ-ਪੈਕੇਟ ਸੈਂਡ ਉੱਤੇ ਫਾਲਬੈਕ ਕਰਦੇ ਹਨ।
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE` ਰਾਹੀਂ ਰਿਸਿਵ-ਸਾਈਡ ਕੋਲੈਸ਼ਨ ਚਾਲੂ/ਬੰਦ ਕਰਦਾ ਹੈ; ਅਸਮਰੱਥ ਪ੍ਰੋਵਾਈਡਰ ਉਹ ਸੈੱਟਿੰਗ ਨਜ਼ਰਅੰਦਾਜ਼ ਕਰਦਾ ਹੈ। ਰਿਸਿਵਡ ਮੈਸੇਜ ਦਾ ਕੰਟਰੋਲ ਬੁਫਰ ਲੰਬਾਈ ਅਤੇ ਓਫ਼ਸੈਟ ਮੁਤਾਬਕ ਇੱਕ-ਇੱਕ ਜਾਂਚਿਆ ਜਾਂਦਾ ਹੈ, ਟ੍ਰੰਕੇਸ਼ਨ ਜਾਂ ਨੁਕਸਾਨ ਉਪਰੰਤ ਡੀ-ਕੋਡਿੰਗ ਰੋਕੀ ਜਾਂਦੀ ਹੈ।
- `set_tos_ecn` IPv4 ਲਈ `IP_TOS` ਲਿਖਦਾ ਹੈ, IPv6 ਲਈ `IPV6_TCLASS` ਲਿਖਦਾ ਹੈ; ਰਿਸੀਵੰਡਰ ਪਾਸੇ `IP_RECVTOS` ਜਾਂ `IPV6_RECVTCLASS` ਰਾਹੀਂ ਜੋੜੇ ਟ੍ਰਾਫਿਕ ਕਲਾਸ ਦੇ ਹੇਠਲੇ ਦੋ ਬਿੱਟ ECN ਕੋਡ-ਪੁਆਇੰਟ ਵਜੋਂ ਲਏ ਜਾਂਦੇ ਹਨ।
- ਡੈਟਾਗ੍ਰਾਮ ਸੌਕਟ ਅਦੋਪਸ਼ਨ ਉਪਰੰਤ `SIO_UDP_CONNRESET = FALSE` ਰਾਹੀਂ ICMP ਪੋਰਟ-ਅਨਰਿਚੇਬਲ ਦਾ ਅਗਲੇ ਰਿਸਿਵਾਂ ਵਿੱਚ `WSAECONNRESET` ਵਜੋਂ ਦਿਖਾਈ ਦੇਣਾ ਰੋਕਦਾ ਹੈ; ਇਕੱਠੇ ਹੀ `IP_RECVTOS` ਚਾਲੂ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, IPv6 ਲਈ ਵਾਢਾ ਨਾਲ `IPV6_RECVTCLASS` ਅਤੇ `IP_RECVTOS` ਚਾਲੂ ਕੀਤੇ ਜਾਂਦੇ ਹਨ।

### Unix ਡੋਮੇਨ ਸੌਕਟ

`uds` ਫੀਚਰ ਚਾਲੂ ਹੋਣਾ ਲਾਜ਼ਮੀ ਹੈ।

- `WinDriver` `UdsDriver` ਅਮਲ ਕਰਦਾ ਹੈ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ਅਤੇ `uds_shutdown` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।
- ਪਾਥ UTF-8 ਵਿੱਚ ਇੰਕੋਡ ਹੋਣ-ਯੋਗ ਫਾਈਲ-ਸਿਸਟਮ ਪਾਥ ਹੋਣਾ ਚਾਹੀਦਾ ਹੈ; ਖਾਲੀ ਪਾਥ, ਪਹਿਲਾ ਬਾਈਟ NUL ਹੋਣ ਵਾਲਾ ਐਬਸਟਰੈਕਟ ਨਾਮ, ਅੰਦਰੂਨੀ NUL, ਅਤੇ ਆਖਰੀ NUL ਨਾਲ ਮਿਲ ਕੇ `sun_path` ਵਿੱਚ ਨਹੀਂ ਫਿਟ ਹੋਣ ਵਾਲੀ ਲੰਬਾਈ—all ਇਨਕਾਰ ਕੀਤੇ ਜਾਂਦੇ ਹਨ।
- Windows `ConnectEx` ਦੇ ਟਾਰਗੇਟ ਸੌਕਟ ਵਿੱਚ ਪਹਿਲਾਂ ਲੋਕਲ ਪਤੇ ਦੀ ਮੰਗ ਕਰਦਾ ਹੈ, ਇਸ ਲਈ ਕਲਾਈਂਟ ਪਹਿਲਾਂ ਤਿੰਨ-ਬਾਈਟ ਖਾਲੀ ਪਤੇ ਬਾਈਂਡ ਕਰਦਾ ਹੈ; `AcceptEx` ਹਰ ਰਿਸਿਵ ਉਪਰੰਤ ਦੋਵਾਂ ਪਾਸਿਆਂ ਦੇ ਪੂਰੇ ਪਤੇ ਸਟੋਰੇਜ਼ ਅਤੇ ਡਾਕੂਮੈਂਟ-ਮੰਗੀ ਮਾਰਜੀਨ ਰਿਜ਼ਰਵ ਕਰਦਾ ਹੈ।
- `uds_bind` `WSAEADDRINUSE` ਮਿਲਣ ਉਪਰੰਤ ਉਹ ਐਂਟਰੀ ਜਾਂਚਦਾ ਹੈ: ਸਿਰਫ਼ ਉਹ ਸੌਕਟ ਫਾਈਲ ਹੀ ਮਿਟਾਈ ਜਾਂਦੀ ਹੈ ਜੋ ਅਜੇ ਵੀ ਰਿ-ਅਨਾਲਾਈਜ਼ਿੰਗ ਪੁਆਇੰਟ ਹੋਵੇ ਅਤੇ ਪ੍ਰੋਬ ਕਨੈਕਸ਼ਨ `WSAECONNREFUSED` ਵਾਪਸ ਕਰੇ; ਐਕਟਿਵ ਲਿਸਨਰ, ਰਿੰਦਰ ਫਾਈਲ, ਡਾਇਰੈਕਟਰੀ ਅਤੇ ਸਿੰਮਬੋਲਿਕ ਲਿੰਕ ਜਿਵੇਂ ਹਨ ਤੇ ਰਹਿੰਦੇ ਹਨ।

### ਫਾਈਲ ਓਪਰੇਸ਼ਨ ਅਤੇ ਜ਼ੀਰੋ-ਕਾਪੀ ਸੈਂਡ

`fs` ਫੀਚਰ ਚਾਲੂ ਹੋਣਾ ਲਾਜ਼ਮੀ ਹੈ।

- `WinFile` `AsRawHandle` ਅਤੇ `Debug` ਅਮਲ ਕਰਦਾ ਹੈ। ਹੈਂਡਲ `Rc<OwnedHandle>` ਵਿੱਚ ਸੰਭਾਲਿਆ ਜਾਂਦਾ ਹੈ, ਹਰ ਪੇਂਡਿੰਗ ਓਪਰੇਸ਼ਨ ਆਪਣਾ ਕਲੋਨ ਰੱਖਦਾ ਹੈ, ਫਿਊਚਰ ਰੱਦ ਕਰਕੇ ਵੈਲਿਊ ਸੌਟ ਕਰਨ ਬਾਅਦ ਵੀ ਅੰਤਿਮ ਹੋਲਡਰ ਵੱਲੋਂ ਬੰਦ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- `WinDriver` `FsDriver` ਅਮਲ ਕਰਦਾ ਹੈ: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ਅਤੇ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- `file_read_at` ਅਤੇ `file_write_at` ਉਪਲੱਬਧ ਹੋਣ ਉਪਰੰਤ `IoRing` ਵਿੱਚ ਸਬਮਿਟ ਕੀਤੇ ਜਾਂਦੇ ਹਨ, ਐਪੈਂਡ-ਲਿਖਣ ਅਤੇ ਅਸਮਰੱਥ ਫਾਈਲ ਹੈਂਡਲ Overlapped ਰਾਹੀਂ ਜਾਂਦੇ ਹਨ; `file_sync` ਪਹਿਲਾਂ ਰਿੰਗ-ਫਲਸ਼ ਵਰਤਦਾ ਹੈ, ਫੈਲੂਰ ਉਪਰੰਤ `FsOffload` ਨੂੰ ਸੌਂਪਦਾ ਹੈ; `file_set_len` ਅਤੇ `file_alloc` `SetFileInformationByHandle` ਦੇ `FileEndOfFileInfo` ਅਤੇ `FileAllocationInfo` ਰਾਹੀਂ ਪੂਰੇ ਹੁੰਦੇ ਹਨ, ਪਿੱਛਲਾ ਸਿਰਫ਼ ਰਿਜ਼ਰਵ ਵਧਾਉਂਦਾ ਹੈ ਘਟਾਉਂਦਾ ਨਹੀਂ; `file_advise` ਡਾਟਾ ਨਹੀਂ ਬਦਲਦਾ, ਸਿੱਧਾ ਫਲ ਕਰਦਾ ਹੈ।
- `overlapped_read_at` ਅਤੇ `overlapped_write_at` ਢੋਅ ਕਰਕੇ ਕੰਪਲੀਸ਼ਨ-ਪੋਰਟ ਪਾਥ ਰਾਹੀਂ ਜਾਂਦੇ ਹਨ, ਤਾਂ ਜੋ ਫਾਲਬੈਕ ਬ੍ਰੈਂਚ ਨੂੰ ਰਿੰਗ-ਸਮਰੱਥ ਕਰਨਲ ਉੱਤੇ ਟਿਕਾ ਕੇ ਜਾਂਚਿਆ ਜਾ ਸਕੇ। `fs_offload_pending_cnt` ਅਤੇ `fs_offload_orphan_cnt` ਅਧੂਰੇ ਅਤੇ ਰੱਦ-ਕੀਤੇ ਪਰ ਹਾਰਵੈਸਟ-ਨਹੀਂ-ਕੀਤੇ ਟਾਸ਼ਕਾਂ ਦੀ ਨਿਗਰਾਨੀ ਕਰਦੇ ਹਨ।
- `FsOffload` ਪਹਿਲੀ ਬਲਾਕਿੰਗ ਫਾਈਲ ਕਾਲ ਉਪਰੰਤ ਸ਼ੁਰੂ ਹੁੰਦਾ ਹੈ, ਸਿੰਗਲ ਥ੍ਰੈਡ ਵਿੱਚ ਓਪਨ, ਸਿੰਕ, ਲੰਬਾਈ-ਬਦਲ, ਪ੍ਰੀ-ਅਲਾਕ, ਮੈਟਾਡਾਟਾ ਅਤੇ ਡਾਇਰੈਕਟਰੀ ਓਪਰੇਸ਼ਨ ਚਲਾਉਂਦਾ ਹੈ; ਟਾਸ਼ਕ ਚੈਨਲ ਰਾਹੀਂ ਪਹੁੰਚਦੇ ਹਨ, ਪੂਰਾ ਨਤੀਜਾ ਅਤੇ ਇੱਕ ਵੇਕਅੱਪ ਲੂਪ ਨੂੰ ਵਾਪਸ ਭੇਜੇ ਜਾਂਦੇ ਹਨ, ਲੂਪ ਖਤਮ ਹੋਣ ਉਪਰੰਤ ਪਹਿਲਾਂ ਚੈਨਲ ਬੰਦ ਕੀਤਾ ਜਾਂਦਾ ਹੈ ਫਿਰ ਥ੍ਰੈਡ ਦੇ ਖਤਮ ਹੋਣ ਦਾ ਇੰਤਜ਼ਾਰ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- `ioring_info` `Option<IoRingSummary>` ਵਾਪਸ ਕਰਦਾ ਹੈ, ਜਿੱਥੇ `version`, `sq_size`, `cq_size` ਅਤੇ `can_read`, `can_write`, `can_flush`, `can_cancel` ਮੌਜੂਦਾ ਰਿੰਗ ਦਾ ਵਰਣਨ ਕਰਦੇ ਹਨ; `ioring_sentinel_cnt` ਅਤੇ `ioring_cqe_cnt` ਵੇਕਅੱਪ ਰਿਕਾਰਡ ਅਤੇ ਕੰਪਲੀਸ਼ਨ ਆਇਤਮਾਂ ਦੀ ਗਿਣਤੀ ਰੱਖਦੇ ਹਨ। ਰਿੰਗ ਅਸਮਰੱਥ ਹੋਣ ਉਪਰੰਤ ਸਾਰੇ ਓਪਰੇਸ਼ਨ Overlapped ਫਾਲਬੈਕ ਵਿੱਚ ਰਹਿੰਦੇ ਹਨ।

### ਕੰਸੋਲ ਸਿਗਨਲ

`signal` ਫੀਚਰ ਚਾਲੂ ਹੋਣਾ ਲਾਜ਼ਮੀ ਹੈ।

- `WinSignal` ਕੰਸੋਲ ਈਵੰਟ ਸਕ੍ਰਾਬਸ਼ੰਪਸ਼ਨ ਹੈਂਡਲ ਹੈ, `WinDriver` `SignalDriver` ਅਮਲ ਕਰਦਾ ਹੈ: `signal_supported` `SignalSet::SHUTDOWN` ਵਾਪਸ ਕਰਦਾ ਹੈ, ਜੋ ਇੰਟਰਫਿਲ, ਐਕਸੀਟ, ਕਲੋਜ਼, ਲਾਗ-ਆਊਟ ਅਤੇ ਟਰਮਿਨੇਟ ਕਵਰ ਕਰਦਾ ਹੈ (`CTRL_CLOSE_EVENT` ਨੂੰ `SignalKind::Close` ਵਜੋਂ ਨਕਸ਼ਿਤ ਕੀਤਾ ਹੈ, `SignalKind::Hangup` ਸਿਰਫ਼ Unix ਤੋਂ ਮਿਲਦਾ ਹੈ, ਇੱਥੇ ਅਸਮਰੱਥ ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ); `signal_open` ਮੰਗੀ ਹੋਈ ਸੈੱਟ ਦੀ ਜਾਂਚ ਕਰਦਾ ਹੈ, `signal_next` ਅਗਲੀ ਡਿਸਪੈਚ ਲਈ ਇੰਤਜ਼ਾਰ ਕਰਦਾ ਹੈ। ਹੈਂਡਲ ਸਿਰਫ਼ ਕਮਜ਼ੋਰ-ਰੈਫਰੈਂਸ ਨਾਲ ਆਪਣੇ ਲੂਪ ਨਾਲ ਜੁੜਿਆ ਹੈ, ਲੂਪ ਤੋੜਨ ਬਾਅਦ ਕਾਲ ਖੁਰਾਕ ਵਾਪਸ ਕਰਦਾ ਹੈ; ਹੋਰ ਲੂਪ ਦੇ ਡ੍ਰਾਈਵਰ ਰਾਹੀਂ ਉਸ ਹੈਂਡਲ ਦੀ ਵਰਤੋਂ ਇਨਕਾਰ ਕੀਤੀ ਜਾਂਦੀ ਹੈ, `signal_close` ਆਈਡੀਐਂਟਾਉਂਂਟ ਸਕ੍ਰਾਬਸ਼ੰਪਸ਼ਨ ਛੋਡਦਾ ਹੈ। ਨਵਾਂ ਹੈਂਡਲ ਖੋਲ੍ਹਨ ਤੋਂ ਪਹਿਲਾਂ ਪੁਰਾਣੀਆਂ ਡਿਸਪੈਚ ਹਾਰਵੈਸਟ ਕੀਤੀਆਂ ਜਾਂਦੀਆਂ ਹਨ, ਈਵੰਟ ਉੱਤੇ ਡੁੱਬੇ ਨਹੀਂ ਜਾਂਦੇ।

### ਗੈਰ-Windows ਕ੍ਰਾਸ-ਬਿਲਡ

ਗੈਰ-Windows ਟਾਰਗੇਟ ਉੱਤੇ ਡ੍ਰਾਈਵਰ, ਨੈੱਟਵਰਕ, ਫਾਈਲ ਅਤੇ ਸਿਗਨਲ ਮਾਡਿਊਲ ਕੰਪਾਈਲ ਨਹੀਂ ਹੁੰਦੇ, ਸਿਰਫ਼ `WinError` ਅਤੇ `From<WinError> for io::Error` ਐਕਸਪੋਰਟ ਹੁੰਦੇ ਹਨ, `platform` ਮਾਡਿਊਲ ਵੀ ਨਹੀਂ ਹੁੰਦਾ। ਉੱਪਰਲਾ ਵਰਕਸਪੇਸ ਇਸ ਕਾਰਨ Linux, macOS ਆਦਿ ਮਾਹੌਲਾਂ ਵਿੱਚ ਕ੍ਰਾਸ-ਪਲੇਟਫਾਰਮ ਕੰਪਾਈਲਿੰਗ ਅਤੇ ਜਾਂਚ ਪੂਰੀ ਕਰ ਸਕਦਾ ਹੈ।
