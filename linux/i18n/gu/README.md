# hio_linux

hio રનટાઇમનું Linux બેકએન્ડ, જે એક સમયે `io_uring` કંપ્લેશન-ઈવન્ટ લૂપ અને `epoll` રેડીનેસ-ઈવન્ટ લૂપ બંને પ્રદાન કરે છે; સિંગલ-કોર એક્ઝિક્યૂશન લૂપ માટે ટોપોલોજી ડિટેક્શન, ક્રોસ-થ્રેડ વેકઅપ, ફિક્સ્ડ ફાઇલ સ્લોટ, TCP, કર્નલ TLS, UDP બેચિંગ અને સેગમેન્ટેશન એગ્રિગેશન, Unix ડોમેઇન સોકેટ તથા ફાઇલ એસિન્ક્રનસ પ્રિમિટિવ પ્રદાન કરે છે.

એક રિલીઝ આર્ટિફેક્ટ રનટાઇમ એનવાયરનમેન્ટ મુજબ બેકએન્ડ સ્વયંપ્તપણે પસંદ કરે છે: નવા કર્નલ `io_uring` વાપરે છે, જૂના કર્નલ કે મર્યાદિત કન્ટેનર `epoll` પર પાછા ફરે છે. બંને લૂપ એક જ સેટ પબ્લિક ટાઇપ શેર કરે છે, `LinuxDriver` અને દરેક હેન્ડલ કંપાઇલ-ટાઇમ બેકએન્ડનું એનમ છે, પ્રોટોકોલ લેયરને વાસ્તવિક ઇમ્પ્લિમેન્ટનું જાણવું જરૂરી નથી.

કંપ્લેશન-ટાઇમ કર્નલ રિક્વેસ્ટ રિટર્ન થાય તે સુધી બફર અને ડેસ્ક્રિપ્ટર સ્ટેટ ધરાવે છે, સામાન્ય સિસ્ટમ થ્રેડ કોઈ ઇંગનો ભાગ નથી. `hio_linux` ઇંગ ઇન્સ્ટન્સ, ઇન-ફ્લાઇટ સ્લોટ અને બફર પૂલને એક જ વર્કર કોર પર પિન કરે છે, ફક્ત ક્રોસ-થ્રેડ વેકઅપ હેન્ડલ `LinuxWake` શેર કરે છે; વેકઅપ ક્રમત્વરૂપે શેઅર્ડ એટોમિક એવેક ફ્લેગ વાપરે છે, સમાન પ્રોસેસના વર્કર કોર સીધા મેસેજ ઇંગ દ્વારા કંપ્લેશન ઈવન્ટ ડિલિવર કરી શકે છે.

## મુખ્ય લક્ષણો

- ડ્યુઅલ બેકએન્ડ ઓટો-એડેપ્ટેશન: `LinuxBackend` ઓટો, ફોર્સ `io_uring` અને ફોર્સ `epoll` વચ્ચે તફાવત મૂકે છે; ઓટો મોડ ડિટેક્શન નિષ્કર્ષ પ્રોસેસ-લેવલ ટ્રી-સ્ટેટ કેશ (અજ્ઞાત, ઉપલબ્ધ, અનુપલબ્ધ) માં સાચવે છે. અજ્ઞાત હોય ત્યારે પહેલા `io_uring_disabled` તપાસે છે પછી વાસ્તવિક ઇંગ બનાવે છે, સફળતા ઉપલબ્ધ નોંધે, કૅપેબિલિટી રિજેકશન અનુપલબ્ધ નોંધે; ઉપલબ્ધ હોય ત્યારે સીધું ઇંગ બનાવે છે, રનટાઇમ પર દિસેબલ કરાય તો અનુપલબ્ધ નોંધે; અનુપલબ્ધ હોય ત્યારે સીધું `epoll` વાપરે છે. તત્કાલીન સિસ્ટમ ક્ષતિજનીતા ફક્ત નીચે પડે છે, કેશ બદલતી નથી.
- નિષ્ફળતાએ નીચે પડવું: `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` કે `EINVAL` પાછું લાવે ત્યારે સ્થાયી રીતે અનુપલબ્ધ નોંધી `epoll` પર સ્વીચ કરે; `io_uring_disabled=2` સિસ્ટમ ડિટેક્ટ નથી કરતી. તત્કાલીન ક્ષતિજનીતા સિવાયના અન્ય એરર સીધા ઉપર ઉકેલે છે અને કેશ નથી કરતી.
- હેન્ડલ ક્રોસ-બેકએન્ડ તરત જ એરર: `epoll` લૂપનું સોકેટ કે ફાઇલ `io_uring` ડ્રાઇવરને આપવાથી `InvalidInput` મળે છે, એ લૂપનું ન હોય તેવા ડેસ્ક્રિપ્ટરને સ્પર્શતું નથી.
- ઝીરો-રેપર કર્નલ ઇન્ટરફેસ: સબમિશન ક્યુ એન્ટ્રી, કમ્પ્લીશન ક્યુ એન્ટ્રી અને શેર્ડ રિંગ હેડ કર્નલ ABI મુજબ બાઇટ-દર-બાઇટ મેપ થાય છે, જે કમ્પાઇલ-ટાઇમ સાઇઝ અને ઑફસેટ એસર્શન દ્વારા ચકાસાય છે, અને તૃતીય-પક્ષ રેપર લાઇબ્રેરીનો ઉપયોગ થતો નથી.
- પ્રોગ્રેસિવ ફીચર નેગોશિયેશન: રિંગ ઇનિશિયલાઇઝેશન કર્નલ વર્ઝનના સપોર્ટ સ્તર મુજબ `EINVAL` ફ્લેગ્સ પર બેકઓફ કરે છે, ઑપકોડ પ્રોબિંગ અને રિંગ ડિસ્ક્રિપ્ટર નોંધણી બંને શક્ય તેટલી સક્ષમ કરવામાં આવે છે અને ગેરહાજર હોય ત્યારે સામાન્ય પાથ પર પાછા ફરે છે.
- હાઇબ્રિડ ક્રોસ-કોર વેકઅપ: `LinuxWake` જાગૃત ફ્લેગ, `eventfd` અને લક્ષ્ય રિંગ ડિસ્ક્રિપ્ટર ધરાવે છે; લક્ષ્ય કોર સૂતું ન હોય ત્યારે સિસ્ટમ કૉલ ટ્રિગર થતો નથી, ક્રોસ-વર્કર-કોર માટે પ્રાથમિકતાએ `IORING_OP_MSG_RING` શૂન્ય-હેન્ડલ ડિલિવરી વાપરવામાં આવે છે, અને સામાન્ય થ્રેડ `eventfd` પર પાછા ફરે છે.
- એસિન્ક્રોનસ કેન્સલેશન અને ઓર્ફન રિક્લેમેશન: જ્યારે `OpFuture` ઇન-ફ્લાઇટ સ્થિતિમાં છોડી દેવાય છે, ત્યારે તે બફરની માલિકી સ્લોટ સંદર્ભને પરિવર્તિત કરે છે અને એસિન્ક કેન્સલેશન કતારબદ્ધ કરે છે; કર્નલ મોડી પરત થયા પછી જ બફર, બફર રિંગમાંથી ઉધાર લીધેલો બ્લોક અથવા નવો પ્રાપ્ત ડિસ્ક્રિપ્ટર પરત કરે છે.
- એક-વાર સબમિટ-વેઇટ: વેક પોલિંગ અને સ્ટેજેડ સબમિશન એક જ `submit_and_wait(1, ...)` માંથી કિર્નલમાં પ્રવેશે છે, જેથી વેઇટ રાઉન્ડ હવે સબમિશન માટે વધારાનો એક સિસ્ટમ કૉલ ચૂકવતો નથી.
- ટેમ્પ બફર પુનઃવિનિયોગ: શોર્ટ-પાથ ઓપન અને નાનું સ્કેટર-ગેઠર ડ્રાઇવર-આંતરિક `ScratchPool` શેર કરે છે; પાથ બફર અને `iovec` ટેબલ રાઉન્ડ-દર-માટે પુનઃવિનિયોગિત થાય છે, આઈડલ હોય ત્યારે રિઝર્વ્ડ કેપ પ્રમાણે થ્રોટલેડ રિક્લેમ થાય છે.
- એક-વાર સ્લોટ લુકઅપ: કંપ્લેશન ઈવેન્ટ એક જ `get_checked_mut` થી સમકાળે જનરેશન વેલિડેટ કરીને સ્લોટ મેળવે છે; મુક્ત અથવા એક્સપાયર્ડ કંપ્લેશન સીધા ફેલાય છે, ટેબલમાં પુનરાવર્તિત લુકઅપ નથી.
- સિંક્રનિસ ડિસ્ટ્રક્શન: `LinuxFile` અને `LinuxSock` એક સિંગલ-કોર `Rc<OwnedFd>` શેર કરે છે; ઇન-ફ્લાઇટ ઓપરેશન દરેકે ક્લોન રાખે છે; `Drop` ડિફોલ્ટ `file_drop` / `sock_drop` મારફતે કૉલિંગ થ્રેડ પર કેન્સલ-સેફ રીતે મુક્ત કરે છે, કોઈ ટાસ્ક ક્યૂ નથી.
- કન્ડિશનલ આઈડલ રિક્લેમ: `has_dirty_reclaim` ત્યારે જ ટ્રૂ થાય છે જ્યારે slab માં રિક્લેમેબલ પેજ દેખાય, રિક્લેમ હૂક રિજિસ્ટર્ડ હોય અથવા સ્ટેજેડ બફર રિઝર્વ્ડ કેપ માતબર થઈ જાય; આથી બઝી-વેઇટ લૂપ અનંત સમય સુધી બ્લોક થઈ રહી શકે છે, સ્પિનિંગ વિના.
- ઓર્થોગોનલ ફીચર સ્લાઇસ: `uring`, `poll` અને `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` દરેક સ્વતંત્રપણે ગેટ કરેલ કમ્પાઇલિંગ; નન-Linux ટાર્ગેટ ખાલી લાઇબ્રેરી તરીકે કમ્પાઇલ થાય છે, ઉપરના વર્કસ્પેસનું ક્રોસ-પ્લેટફોર્મ ચેક પૂર્ણ થાય તે ખાતરી કરે છે.
- હાર્ડવેર અને પર્યાવરણ ઓળખ: શેર થયેલી ટોપોલોજી ડિટેક્શન એક જ ટ્રાવર્સલમાં દરેક પ્રમાણિત CPUનું `cpu_capacity` વાંચે છે, સ્નેપશોટ સીધું જ અંતિમ Perf/Eff વર્ગીકરણ આપે છે (`/sys/devices/cpu_atom/cpus` યાદી અને `cpu_capacity`ના અતિમૂલ્યો; બંનેમાં માહિતી ન હોય તો Perf માનવામાં આવે); `tune` મોડ્યુલ વર્તમાન પ્રક્રિયાના cgroup v2 `cpu.max` (અથવા v1 `cpu,cpuacct` માઉન્ટ હેઠળના `cpu.cfs_quota_us`) પૂર્વજ શૃંખલા પરથી CPU ક્વોટા નક્કી કરે છે, ACPI પ્લેટફોર્મ પાવર સ્તર અથવા બેટરી સ્થિતિ પરથી લો-પાવર મોડ નક્કી કરે છે; `ProfileEnv` `hio`ના રન-ટાઇમ બિલ્ડર દ્વારા ગોઠવાય છે, તે માત્ર મૂળભૂત પેજ કદ અને પ્રીસેટ ધરાવે છે, ક્વોટા, લો-પાવર અને ટોપોલોજી સ્નેપશોટ `HardwareProfile` તારવતી વખતે ગણવામાં લેવાય છે. `probe_eff_cpu_li` એક જ ડિટેક્શનમાં ઊર્જા-કાર્યક્ષમ કોરની યાદી આપે છે, `confine_eff_cpu` બ્લોકિંગ વર્કરને તે જૂથ સુધી મર્યાદિત કરે છે, `bind_local_numa` પ્રથમ પ્રમાણિત કોરના NUMA નોડ માટે `MPOL_PREFERRED` સેટ કરે છે, જે કોલર પહેલેથી ટોપોલોજી ધરાવે છે તે `bind_local_numa_node` વડે સીધું નોડ નિર્દિષ્ટ કરે છે; કર્નેલ સમર્થન ન હોય, પરવાનગી અપૂર્ણ હોય અથવા નોડ સીમા પાર હોય તો `false` પરત કરે છે, નિષ્ફળતા નથી.
- શેઅર્ડ Linux પ્રિમિટિવ: ટોપોલોજી, ક્લોક, સિગ્નલ એન્જિન, બેચ ડાયરીટી સ્કેનિંગ, પ્રોસેસ સ્પોન, શેઅર્ડ મેમરી, ફાઇલ વૉચિંગ અને કર્નલ TLS [hio_linux_sys](https://docs.rs/hio_linux_sys) દ્વારા કેન્દ્રિત રીતે ઇમ્પ્લિમેન્ટ થાય છે, આ ક્રેટ ફક્ત કોન્ટ્રાક્ટ બાઇન્ડિંગ અને રી-એક્સપોર્ટ કરે છે.

## ફીચર ગેટિંગ

- ડિફૉલ્ટ વૈશિષ્ટ્ય (`uring`, `poll`): બે બેકએન્ડમાંથી પસંદગી શક્ય
- `uring` (`hio_uring` સાથે સક્રિય થાય): `io_uring` કમ્પ્લીશન-ટાઇપ લૂપ અને `hio_uring`ના મૂળબનાવટી રિંગ ઓપકોડ કોન્સ્ટન્ટ
- `poll` (`hio_epoll` સાથે સક્રિય થાય): `epoll` રેડી-ટાઇપ લૂપ
- `net` (`hio_posix/net` અને બંને બેકએન્ડ `net` સાથે સક્રિય થાય): બંને બેકએન્ડમાં સામાન્ય `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`; `io_uring` ની નિશ્ચિત ફાઇલ-સ્લોટ ટેબલ
- `tcp` (`net`, `hio_posix/tcp` અને બંને બેકએન્ડ `tcp` સાથે સક્રિય થાય): `TcpDriver`; `io_uring` બફર રિંગ દ્વારા મેનેજ્ડ રિસિવ (અને `ENOBUFS` પુનઃપૂર્તિ સાથે) અને `SEND_ZC`, `epoll` રેડી-ડ્રિવન સંકેતન-પ્રાપ્તિ
- `ktls` (`hio_linux_sys/ktls` સાથે સક્રિય થાય): `SOL_TLS` / `TCP_ULP` કી ઇન્સ્ટોલેશન; `tcp` પણ એસાથે સક્રિય હોય ત્યારે `LinuxSock` `AsKtlsFd` અમલ કરે છે, આ વૈશિષ્ટ્ય સક્રિય થયા પછી `ktls_supported` ડિટેક્શન પરિણામ જણાવે છે, `install_ktls` `install_ktls_stream` દ્વારા સંકેતન અને પ્રાપ્તિની કીઓ ઇન્સ્ટોલ કરે છે
- `udp` (`net`, `hio_posix/udp` અને બંને બેકએન્ડ `udp` સાથે સક્રિય થાય): `UdpDriver`, બેચ સંકેતન-પ્રાપ્તિ, `set_ttl` / `dont_frag_ok` અને નોન-બ્લોકિંગ બર્સ્ટ-ફાસ્ટ પાથ; `io_uring`માં વધુમાં GSO/GRO સેગમેન્ટેશન-એગ્રિગેશન
- `uds` (`net`, `hio_posix/uds` અને બંને બેકએન્ડ `uds` સાથે સક્રિય થાય): `UdsDriver` અમલ, `AF_UNIX` પાથ અને એબ્સ્ટ્રેક્ટ સોકેટની એસિંક્રોનસ કનેક્શન સ્થાપન-સંકેતન-પ્રાપ્તિ
- `fs` (`hio_posix/fs`, `hio_linux_sys/fs` અને બંને બેકએન્ડ `fs` સાથે સક્રિય થાય): `LinuxFile`, `FsDriver` ની નિશ્ચિત-સ્થાન રીડ-રાઇટ, `O_DIRECT`, `fsync`/`fdatasync`, પ્રિ-એલોકેશન અને ડિરેક્ટરી વ્યવસ્થા
- `signal` (`hio_posix/signal`, `hio_linux_sys/signal` અને બંને બેકએન્ડ `signal` સાથે સક્રિય થાય): `SignalDriver`, `LinuxSignal`; બંને બેકએન્ડમાં સામાન્ય `sigaction` હેન્ડલર અને વેકઅપ ડિસ્ક્રિપ્ટર સ્લોટ
- `shm` (`hio_linux_sys/shm` અને બંને બેકએન્ડ `shm` સાથે સક્રિય થાય): `ShmDriver` અને `LinuxShm`
- `proc` (`hio_linux_sys/proc` અને બંને બેકએન્ડ `proc` સાથે સક્રિય થાય): `ProcSpawnDriver`, `proc_spawn` અને `proc_kill`
- `tty` (`hio_posix/tty` અને બંને બેકએન્ડ `tty` સાથે સક્રિય થાય): `TtyDriver` અને `PosixRawGuard`
- `watch` (`hio_linux_sys/watch` અને બંને બેકએન્ડ `watch` સાથે સક્રિય થાય): `WatchDriver`, ડિરેક્ટરી લિસનિંગ, પ્રક્રિયા-એક્ઝિટ પ્રતીક્ષા, ક્રૂડ ડિસ્ક્રિપ્ટર પ્રતીક્ષા અને `LinuxMountWatch` / `LinuxMountWatchHandle`

ટુંકામાં ટુંકામાં `uring` અથવા `poll` એક જરૂરી છે, અન્યથા Linux ટાર્ગેટ કમ્પાઇલ નિષ્ફળ થાય. `fs` અને `tcp` બંને એનબલ હોય ત્યારે, `LinuxDriver` વધારે `SendFileDriver` ઇમ્પ્લિમેન્ટ કરે છે: `io_uring` પાઇપ પૂલ `splice` વાપરે છે, `epoll` `sendfile` વાપરે છે.

## ફાઇલ લેઆઉટ

આ ક્રેટ ફક્ત બેકએન્ડ સ્પષ્ટતા અને પોર્ટેબલ હેન્ડલ લેયર જાળવે છે, બે ઈવન્ટ લૂપની ઇમ્પ્લિમેન્ટેશન તેમના અનુક્રમે બેકએન્ડ ક્રેટમાં છે.

- `src/lib.rs`: મોડ્યુલ ગોઠવણી, ફીચર ગેટિંગ અને ક્રેટ રૂટ પબ્લિક એક્સપોર્ટ્સ.
- `src/tune.rs`: P/E કોર ટાઇપ અને એફિશિયન્ટ કોર યાદી, cgroup CPU ક્વોટા, લો-પાવર સ્ટેટ અને NUMA લોકલ બાઇન્ડિંગ ડિટેક્શન.
- `src/select/mod.rs`: `LinuxBackend` પસંદગી, એકમાત્ર ડિટેક્શન, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` અને વિવિધ હેન્ડલ એન્યુમરેશન વચ્ચેના કરારનું ફોરવર્ડિંગ; `forward!`, `forward_pair!`, `forward_async_triple!` જેવા ડિક્લેરેટિવ મેક્રો વેરિએન્ટ અનુસાર ફોરવર્ડિંગ અમલ ઉત્પન્ન કરે છે.
- `src/select/cache.rs`: પ્રક્રિયા-સ્તરના `io_uring` ઉપલબ્ધતાનું ત્રણ-સ્થિતિ કૅશ (અજ્ઞાત, ઉપલબ્ધ, અનુપલબ્ધ); દરેક વર્ક કોર એક જ ડિટેક્શનના નિષ્કર્ષ સાંચરિત કરે છે.
- `src/select/fut.rs`: બેકએન્ડ મુજબ સીધું future ફોરવર્ડ કરે છે, કોરૂટિનની વધારાની પડદા પાથરતું નથી, જેથી એક વધારાનું પોલિંગ અને દ્વિતીયવાર સ્ટેટ-મશીન બચે છે.
- `src/select/net.rs`: બંને બેકએન્ડમાં સામાન્ય `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw`, અને `LinuxSock` માટે `AsKtlsFd` કી-ઇન્સ્ટોલ.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: દરેક ડ્રાઇવર કોન્ટ્રાક્ટને વર્તમાન બેકએન્ડ મુજબ `io_uring` અથવા `epoll` પર ફોરવર્ડ કરે છે.
- ટોપોલોજી, ક્લોક, સિગ્નલ એન્જિન, બેચ ડિરેક્ટરી સ્કેનિંગ, પ્રોસેસ ફોર્કિંગ, શેર્ડ મેમરી, ફાઇલ લિસનિંગ અને કર્નલ TLS hio_linux_sys દ્વારા અમલમાં મૂકાયેલા છે; crateના રૂટમાં માત્ર `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` અને kTLS ઇન્ટરફેસ ફરી એક્સપોર્ટ કરવામાં આવ્યા છે.
- `io_uring` કંપ્લેશન-ટાઇમ ઇમ્પ્લિમેન્ટેશન (કર્નલ ABI, ઇંગ, કેન્સલ, વેકઅપ, સોકેટ, બફર ઇંગ અને ફાઇલ પ્રિમિટિવ) [hio_uring](https://docs.rs/hio_uring) માં છે.
- `epoll` રેડીનેસ-ટાઇમ ઇમ્પ્લિમેન્ટેશન [hio_epoll](https://docs.rs/hio_epoll) માં છે.
- `examples/wake_cancel.rs`: ક્રોસ-થ્રેડ વેકઅપ, એસિન્ક નોપ ઑપરેશન અને ટાઇમઆઉટ બફર રિટર્નનું ડેમો.

## ઉપયોગ અને ઇન્ટરફેસ

નીચેનું સંપૂર્ણ રન-કરી શકાય તેવું ઉદાહરણ `examples/wake_cancel.rs` ને અનુરૂપ છે:

```rust
//! એક Linux ઈવન્ટ લૂપ પર મિક્સ્ડ વેકઅપ, એસિન્ક્રનસ નો-ઓપ અને ટાઇમઆઉટ બફર રિટર્ન.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// io_uring લૂપ.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// ડેમો ચલાવવું.
  pub fn run() -> io::Result<()> {
    // રો નો-ઓપ અને ટાઇમઆઉટ સ્લોટ ફક્ત કંપ્લેશન-ટાઇમ બેકએન્ડમાં જ હોય છે.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // સામાન્ય સિસ્ટમ થ્રેડ કોઈ ઇંગ ધરાવતું નથી, તેથી ફક્ત ઈવન્ટ કાઉન્ટ વધાવી શકે છે.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // એસિન્ક્રનસ નો-ઓપ એક જ લૂપ દ્વારા પૂર્ણ થાય છે.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // ટાઇમઆઉટ બફરને જીવંત રાખે છે, મુદત પૂરી થઈ પછી મૂળ રૂપમાં પાછું લાવે છે.
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### બેકએન્ડ સ્પષ્ટતા

- `LinuxBackend::Auto` ડિફૉલ્ટ ઓટો-ડિટેક્શન: એનવાયરનમેન્ટ વેરિયબલ `HIO_LINUX_BACKEND` પ્રાથમિકતા, પછી `/proc/sys/kernel/io_uring_disabled` વાંચે છે, છેલ્લું એક વાસ્તવિક `io_uring_setup` વૈકલ્પિક; સફળ રીતે બનાયેલું ઇંગ સીધું ઉપયોગમાં લેવાય છે, વધારાનું પ્રોબ ઇંગ બનાવતું નથી.
- `HIO_LINUX_BACKEND` `auto`, `uring`, `io_uring`, `epoll` અને `poll` ગ્રહણ કરે છે, અન્ય મૂલ્યો `InvalidInput` પાછું લાવે છે.
- `LinuxDriver::with_backend` સ્પષ્ટ રીતે બેકએન્ડ ફોર્સ કરી શકે છે; કમ્પાઇલ ન થયેલું બેકએન્ડ રિક્વેસ્ટ `Unsupported` પાછું લાવે છે.
- `LinuxDriver::backend` વાસ્તવિકમાં વપરાયેલું `IoUring` કે `Epoll` પાછું લાવે છે.
- `LinuxPlatform::new_driver` `LinuxDriver::new` સમાન છે, ઓટો મોડ વાપરે છે.

### મૂળભૂત ડ્રાઇવર અને ક્રોસ-કોર વેકઅપ

- `LinuxPlatform` એ `Platform` લાગુ કરે છે, `new_driver` દ્વારા વર્તમાન થ્રેડ સાથે બંધાયેલ `Rc<LinuxDriver>` અને થ્રેડ-ક્રોસ પાસ કરી શકાય તેવું `LinuxWake` બનાવે છે.
- `LinuxDriver` એ `IoDriver` અમલમાં મૂકે છે (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), અને `cfg`, `live_slot_cnt`, `as_uring` તથા `as_epoll` પૂરા પાડે છે. કમ્પ્લીશન મેથડ્સ અને રિંગ ઓબ્ઝર્વેશન મેથડ્સ (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) ચોક્કસ લૂપ સાથે સંબંધિત છે; `as_uring()` દ્વારા `UringDriver` મેળવ્યા પછી તેમને કૉલ કરવામાં આવે છે.
- `LinuxWake` `RemoteWake` ઇમ્પ્લિમેન્ટ કરે છે, `wake` સામાન્ય થ્રેડ માટે છે, `wake_from_core` કૉલિંગ થ્રેડ ડ્રાઇવર ધરાવતું હોય અને બંને છેડે `io_uring` હોય ત્યારે પ્રાથમિકતા મેસેજ ઇંગ ડાયરેક્ટ ડિલિવેરી, અન્યથા `eventfd` પર પાછું નીચે.

### ટોપોલોજી પ્રોબિંગ અને ક્લોક

- `LinuxTopo` એ `Topology` લાગુ કરે છે, જે સિસ્ટમ CPU, NUMA નોડ્સ, હાઇપરથ્રેડિંગ ગ્રુપ્સ અને cpuset/cgroup મર્યાદાઓ વાંચે છે તથા કોર એફિનિટી બાઇન્ડિંગ પ્રદાન કરે છે.
- `LinuxClock` એ `Clock` લાગુ કરે છે, `mono_now_ns` મોનોટોનિક નેનોસેકન્ડ ટાઇમસ્ટેમ્પ પરત કરે છે.
- `platform::IS_NATIVE` દર્શાવે છે કે વર્તમાન બિલ્ડ Linux પ્લેટફોર્મ માટે છે કે નહીં.

### સામાન્ય સોકેટ્સ અને ફિક્સ્ડ ફાઇલ ટેબલ

`net` ફીચર સક્ષમ કરવું જરૂરી છે.

- `UnboundSock` ચોક્કસ ઈવન્ટ લૂપ સાથે બાંધેલ ન હોય તેવા અંદરના સોકેટ ડેસ્ક્રિપ્ટરને એન્કેપ્સ્યુલેટ કરે છે (`AsRawFd` અને `AsFd` ઇમ્પ્લિમેન્ટ, `domain` / `sock_type` પ્રોટોકોલ ફેમિલિ અને ટાઇપ જોવા માટે), `sock_adopt` દ્વારા ટાર્ગેટ કોર પર માઇગ્રેટ થઈ શકે છે.
- `LinuxSock` `io_uring` અથવા `epoll` વેરિયન્ટથી બનેલું છે, `raw_fd`, `domain`, `sock_type` અને `detach_fd` પ્રદાન કરે છે; `io_uring` વેરિયન્ટમાં ફિક્સ્ડ ફાઇલ સ્લોટ ઇન્ડેક્સ `fixed_idx` પણ છે, ઓવનર્શિપ ડિસ્ટ્રક્ટ સાથે સ્વયંપ્ત રીતે સ્લોટ નિરજીસ્ટર કરે છે અને ડેસ્ક્રિપ્ટર બંધ કરે છે.
- `LinuxBufPool`, `LinuxManagedBuf` અને `LinuxManagedBufRaw` પેજ-આધારિત એરેનામાં સંચાલિત રિસીવ બફર્સ પૂરા પાડે છે, `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` અને `mapped_byte_cnt`નું નિરીક્ષણ કરે છે, તથા સીધા `alloc` થી એક બફર ભાડે લઈ શકાય છે (પરિણામ `IoResult`); `tcp` સાથે સક્રિય કરવામાં આવે ત્યારે `io_uring` વેરિઅન્ટમાં વધુમાં `pbuf_active`, `pbuf_inc` અને `enobuf_cnt` હોય છે; આ ત્રણેય ઓબ્ઝર્વેશન્સ `epoll`ના પૂલ પર `None` પાછા આપે છે (રેડી-સ્ટેટ બેકએન્ડમાં provided buffer ring હોતું નથી), કમ્પ્લીશન પૂલ હંમેશાં ચોક્કસ મૂલ્ય પાછા આપે છે; `epoll` વેરિઅન્ટ કર્નલના બાઇટ સંકેતો અનુસાર જરૂર પડતાં ભાડે લે છે.
- `LinuxDriver` ના બે બેકએન્ડ બંને `NetDriver` ઇમ્પ્લિમેન્ટ કરે છે (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, ડિફૉલ્ટ `sock_drop`); ફિક્સ્ડ ફાઇલ ટેબલ ઓબ્સર્વેશન (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` હેઠળ શૂન્ય પાછું લાવે છે.

### TCP ટ્રાન્સપોર્ટ અને કર્નલ એન્ક્રિપ્શન

- `tcp` ફીચર સક્ષમ કર્યા પછી, `LinuxDriver` એ `TcpDriver` લાગુ કરે છે, જેમાં `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO કનેક્શન સ્થાપન સપોર્ટ કરે છે), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` અને `tcp_shutdown` નો સમાવેશ થાય છે.
- `tcp` અને `ktls` બંને સક્રિય હોય ત્યારે, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` કોન્સ્ટન્ટ્સ અને `TlsCryptoInfo` શ્રેણીની સ્ટ્રક્ચર્સ એક્સપોર્ટ કરવામાં આવે છે. `LinuxSock`નું `AsKtlsFd` અમલીકરણ `ktls_supported` દ્વારા `probe_kernel_tls`ના કૅશ કરેલા પરિણામનું અહેવાલ આપે છે; `install_ktls` પહેલાં `install_ktls_stream` દ્વારા નોન-સ્ટ્રીમિંગ હેન્ડલ્સને નકાર્યા પછી ટ્રાન્સમિશન અને રિસેપ્શન કીઓ ઇન્જેક્ટ કરે છે.

### UDP બેચિંગ અને સેગમેન્ટ એગ્રિગેશન

`udp` ફીચર સક્ષમ કરવું જરૂરી છે.

- `LinuxDriver` એ `UdpDriver` અમલ કરે છે, જેમાં સમકાલીન કન્ફિગરેશન (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), અસમકાલીન એકલ-પેકેટ અને બેચ રિસીવ/સેન્ડ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) તથા નોન-બ્લોકિંગ ફાસ્ટ પાથ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) સમાવે છે.
- એક બેચની મહત્તમ મર્યાદા બેચ ક્ષમતા દ્વારા નક્કી થાય છે; GSO એકલ-પેકેટ લોડ મહત્તમ મર્યાદા પ્રોટોકોલ ફેમિલી પ્રમાણે IPv4 માટે 65507 બાઇટ / નેટિવ IPv6 માટે 65487 બાઇટ સુધી ઘટે છે (`gso_max_seg` પ્રોબ નિષ્ફળ થાય અથવા ડાઉનગ્રેડ થાય ત્યારે 1 વાપસ કરે); કર્નલ `UDP_SEGMENT` સપોર્ટ ન કરતું હોય અથવા મર્યાદા પાર થવાથી ભૂલ આવે તો આપોઆપ વિભાજિત કરે અથવા `sendmmsg` પાથ પર સ્વિચ કરીને મોકલે.

### Unix ડોમેન સોકેટ્સ

`uds` ફીચર સક્ષમ કરવું જરૂરી છે.

- `LinuxDriver` એ `UdsDriver` લાગુ કરે છે, જે `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` અને `uds_shutdown` પ્રદાન કરે છે, તથા પાથ અને એબ્સ્ટ્રેક્ટ નેમસ્પેસ સોકેટ્સને સપોર્ટ કરે છે.

### ફાઇલ ઑપરેશન્સ અને ઝીરો-કૉપી સેન્ડ

- `fs` ફીચર એનબલ કર્યા પછી `LinuxFile` (`raw_fd` અને `AsRawFd`) એક્સપોર્ટ થાય છે, `LinuxDriver` `FsDriver` ઇમ્પ્લિમેન્ટ કરે છે, `Cap::direct_io` સાચું, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` હેઠળ `SyncMode::Data` અને `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` વાપરે છે, `epoll` હેઠળ `fdatasync`, `SyncMode::Full` `fsync` વાપરે છે), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ડિફૉલ્ટ `file_drop`, અને `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `fs` અને `tcp` બંને એનબલ હોય ત્યારે, `LinuxDriver` `SendFileDriver::send_file_raw` ઇમ્પ્લિમેન્ટ કરે છે: `io_uring` કોર-ઇન્ટરનલ પેયરિયડ પાઇપ કેશ કરે છે અને `splice` દ્વારા ફાઇલ ઇન્ટર્વલને સ્ટ્રીમિંગ સોકેટ પર એસિન્ક્રનસ રીતે સ્થાનાંતરિત કરે છે, `epoll` `sendfile(2)` વડે એ જ ઝીરો-કૉપી સેન્ડ પૂર્ણ કરે છે.
- `io_uring` ફિક્સ્ડ બફર સપોર્ટ કરે છે: `register_buf_li` `IoSliceRaw` યાદીથી `IORING_REGISTER_BUFFERS` રજીસ્ટર કરે છે, `file_read_fixed_at` અને `file_write_fixed_at` સ્લોટ ઇન્ડેક્સ મુજબ `READ_FIXED` / `WRITE_FIXED` વાપરે છે, દરેક ટ્રાન્સફરના લોક-પેજ ઓવરહેડથી બચાવે છે; `unregister_buf_li` નિરજીસ્ટર કરે છે, ડ્રાઇવર ડિસ્ટ્રક્ટ પહેલેથી બંધ કરતા પહેલા સ્વયંપ્ત નિરજીસ્ટર કરે છે.
- `register_buf_li` `unsafe` મેથડ છે: રજીસ્ટ્રેશન દરમિયાન બફરનું ઍદ્રેસ અને લંબાઈ વાલિડ રહેવી જોઈએ, ઇલેક્ટ કરાય કે રીએલોકેટ થાય નહીં. `epoll` બેકએન્ડમાં ફિક્સ્ડ બફર ટેબલ નથી, રજીસ્ટ્રેશન `Unsupported` પાછું લાવે છે, નિરજીસ્ટ્રેશન નો-ઓપ છે.

### બિન-Linux ક્રોસ-બિલ્ડ

નન-Linux ટાર્ગેટ હેઠળ ડ્રાઇવર, નેટવર્ક અને ફાઇલ ટાઇપ્સ એક્સપોર્ટ નથી થાય, ક્રેટનું મુખ્ય અંશ ખાલી છે, ઉપરના વર્કસ્પેસ macOS, Windows વગેરે એનવાયરનમેન્ટમાં ક્રોસ-પ્લેટફોર્મ કમ્પાઇલિંગ અને ચેક પૂર્ણ કરી શકે તે ખાતરી કરે છે.
