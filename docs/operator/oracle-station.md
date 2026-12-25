# A TURN station on Oracle's free machine

Checked against Oracle's pages in December 2026; not yet tried on Oracle itself.

What is free without a time limit ([Oracle's list](https://docs.oracle.com/en-us/iaas/Content/FreeTier/resourceref.htm)):
10 TB sent a month, and either machine below, only in the account's home region.
[The card is not charged unless you upgrade the account](https://docs.oracle.com/iaas/Content/FreeTier/freetier.htm),
so never press "Upgrade".

| Machine | Line to the internet | Notes |
| --- | --- | --- |
| `VM.Standard.A1.Flex`, 1 OCPU, 1 GB memory | faster | Often "out of host capacity" |
| `VM.Standard.E2.1.Micro` | 50 Mbit/s | Enough for about 8 viewers at 5 Mbit/s |

1. **Home region:** Sweden Central (Stockholm), else Germany Central (Frankfurt).
   It cannot be changed later.
2. **Compute > Instances > Create instance.** Image: Canonical Ubuntu 24.04. Shape:
   A1.Flex with 1 OCPU and 1 GB; if there is no capacity, try another
   availability domain (Frankfurt has three), then E2.1.Micro. Public subnet
   with a public IPv4 address. Save the SSH key. Leave the boot volume as it is.
   Under the advanced options, choose `station.py` as the cloud-init script.
3. **The subnet's security list > Add ingress rules:** source `0.0.0.0/0`, UDP,
   destination port `3478`; and the same with `49152-50175`.
4. After about five minutes: `ssh ubuntu@ADDRESS sudo relay-station status`.

## When Oracle takes the machine back

Oracle may reclaim a free machine which for 7 days uses less than 20 % of its
processor (95th percentile) and 20 % of its network, and on A1 also less than 20 %
of its memory. All of them must hold. Ubuntu alone normally fills more than 20 % of
1 GB, so the small A1 machine should not count as idle, without any made-up traffic.
The Micro machine will.

Oracle has written that [idle machines are stopped, a week after a
mail](https://community.oracle.com/customerconnect/discussion/663398/compute-instance-idle),
and that they can be started again if the shape is available in the region. The
current documentation only says "reclaimed". Start it under Compute > Instances. The
station comes back by itself with its secret and its count. If it is gone for good,
make a new one and put the new address and secret in the Friends server's settings.

Relay does without it meanwhile: calls go back to iroh's relay by themselves, and
the Friends server hands out no sign-ins while the station does not answer.
