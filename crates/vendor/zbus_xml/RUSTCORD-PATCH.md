# RustCord dependency compatibility patch

Upstream zbus_xml 4.0.0, registry source corresponding to upstream commit
25876f399b068749c337374505c35e92dc9e5872 (z-galaxy/zbus, zbus_xml).
Original author and MIT license preserved. The patch upgrades the actual
quick-xml dependency from 0.30 to 0.41.0 and accommodates the separated
serialization error type without changing the parsing buffer bound.
This addresses the old XML dependency, not all accessibility or RustSec findings.
